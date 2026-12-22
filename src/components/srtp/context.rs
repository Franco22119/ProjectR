use crate::log::prelude::*;
use hmac::{Hmac, Mac};
use openssl::memcmp;
use openssl::symm::{Cipher, Crypter, Mode};
use sha1::Sha1;
use std::collections::HashMap;
use std::sync::mpsc::Sender;

type HmacSha1 = Hmac<Sha1>;

const SRTP_TAG_LEN: usize = 10;
const SRTCP_INDEX_LEN: usize = 4;
const SRTCP_E_BIT: u32 = 0x8000_0000;
const REPLAY_WINDOW_SIZE: u64 = 64;

#[derive(Debug, Clone, Default)]
struct RtpStreamState {
    initialized: bool,
    roc: u32,
    highest_seq: u16,
    replay_mask: u64,
}

#[derive(Debug, Clone, Default)]
struct RtcpStreamState {
    next_index: u32,
    highest_index: u32,
    initialized: bool,
    replay_mask: u64,
}

/// Contexto SRTP/SRTCP compatible con RFC 3711 (AES-128-CM + HMAC-SHA1-80).
#[derive(Debug)]
pub struct SrtpContext {
    srtp_encr_key: [u8; 16],
    srtp_auth_key: [u8; 20],
    srtp_salt: [u8; 14],
    srtcp_encr_key: [u8; 16],
    srtcp_auth_key: [u8; 20],
    srtcp_salt: [u8; 14],
    rtp_states: HashMap<u32, RtpStreamState>,
    rtcp_states: HashMap<u32, RtcpStreamState>,
    pub ssrc: u32,
    logger: Sender<LogMessage>,
}

impl SrtpContext {
    /// Inicializa un contexto SRTP/SRTCP derivando las claves de sesión según RFC 3711 §4.3.1.
    pub fn new(
        master_key: &[u8; 16],
        master_salt: &[u8; 14],
        ssrc: u32,
        logger: Sender<LogMessage>,
    ) -> Result<Self, String> {
        log_info(&logger, &format!("[SRTP INIT] ssrc={}", ssrc));

        let srtp_encr_key = derive_key_16(master_key, master_salt, 0x00)?;
        let srtp_auth_key = derive_key_20(master_key, master_salt, 0x01)?;
        let srtp_salt = derive_salt_14(master_key, master_salt, 0x02)?;

        let srtcp_encr_key = derive_key_16(master_key, master_salt, 0x03)?;
        let srtcp_auth_key = derive_key_20(master_key, master_salt, 0x04)?;
        let srtcp_salt = derive_salt_14(master_key, master_salt, 0x05)?;

        Ok(Self {
            srtp_encr_key,
            srtp_auth_key,
            srtp_salt,
            srtcp_encr_key,
            srtcp_auth_key,
            srtcp_salt,
            rtp_states: HashMap::new(),
            rtcp_states: HashMap::new(),
            ssrc,
            logger,
        })
    }

    /// Calcula el largo real del encabezado RTP (12 + 4*CC + extensión si X=1).
    fn rtp_header_len(rtp: &[u8]) -> Result<usize, String> {
        if rtp.len() < 12 {
            return Err("RTP demasiado corto".into());
        }
        let cc = (rtp[0] & 0x0F) as usize;
        let has_ext = (rtp[0] & 0x10) != 0;
        let mut header_len = 12 + cc * 4;
        if rtp.len() < header_len {
            return Err("RTP truncado en CSRC".into());
        }
        if has_ext {
            if rtp.len() < header_len + 4 {
                return Err("RTP truncado en cabecera de extensión".into());
            }
            let ext_words = u16::from_be_bytes([rtp[header_len + 2], rtp[header_len + 3]]) as usize;
            header_len += 4 + ext_words * 4;
            if rtp.len() < header_len {
                return Err("RTP truncado en datos de extensión".into());
            }
        }
        Ok(header_len)
    }

    /// Estima el índice de paquete (ROC + seq) sin mutar estado (RFC 3711 Appendix A).
    fn estimate_roc(state: &RtpStreamState, seq: u16) -> u32 {
        if !state.initialized {
            return 0;
        }
        let s_l = state.highest_seq;
        let mut v = state.roc;
        if s_l < 32768 {
            if seq.wrapping_sub(s_l) > 32768 {
                v = state.roc.saturating_sub(1);
            }
        } else if s_l.wrapping_sub(32768) > seq {
            v = state.roc.wrapping_add(1);
        }
        v
    }

    fn packet_index(roc: u32, seq: u16) -> u64 {
        ((roc as u64) << 16) | (seq as u64)
    }

    fn check_replay_rtp(state: &RtpStreamState, idx: u64) -> bool {
        if !state.initialized {
            return true;
        }
        let highest = Self::packet_index(state.roc, state.highest_seq);
        if idx > highest {
            return true;
        }
        let diff = highest - idx;
        if diff >= REPLAY_WINDOW_SIZE {
            return false;
        }
        (state.replay_mask & (1u64 << diff)) == 0
    }

    fn update_replay_rtp(state: &mut RtpStreamState, roc: u32, seq: u16) {
        let idx = Self::packet_index(roc, seq);
        if !state.initialized {
            state.initialized = true;
            state.roc = roc;
            state.highest_seq = seq;
            state.replay_mask = 1;
            return;
        }
        let highest = Self::packet_index(state.roc, state.highest_seq);
        if idx > highest {
            let diff = idx - highest;
            if diff >= REPLAY_WINDOW_SIZE {
                state.replay_mask = 1;
            } else {
                state.replay_mask = (state.replay_mask << diff) | 1;
            }
            state.roc = roc;
            state.highest_seq = seq;
        } else {
            let diff = highest - idx;
            if diff < REPLAY_WINDOW_SIZE {
                state.replay_mask |= 1u64 << diff;
            }
        }
    }

    /// Aplica protección SRTP (RFC 3711) a un paquete RTP en el lugar.
    pub fn protect(&mut self, rtp: &mut Vec<u8>) -> Result<(), String> {
        let header_len = Self::rtp_header_len(rtp)?;
        let seq = u16::from_be_bytes([rtp[2], rtp[3]]);
        let ssrc = u32::from_be_bytes([rtp[8], rtp[9], rtp[10], rtp[11]]);

        let roc = {
            let state = self.rtp_states.entry(ssrc).or_default();
            let roc = Self::estimate_roc(state, seq);
            Self::update_replay_rtp(state, roc, seq);
            roc
        };

        log_debug(
            &self.logger,
            &format!("[SRTP PROTECT] ssrc={} seq={} roc={}", ssrc, seq, roc),
        );

        let iv = build_iv(&self.srtp_salt, ssrc, ((roc as u64) << 16) | (seq as u64));
        aes_ctr_in_place(&self.srtp_encr_key, &iv, &mut rtp[header_len..])?;

        let tag = compute_hmac_sha1(&self.srtp_auth_key, rtp, Some(&roc.to_be_bytes()))?;
        rtp.extend_from_slice(&tag[..SRTP_TAG_LEN]);

        Ok(())
    }

    /// Verifica integridad, anti-replay y descifra un paquete SRTP.
    pub fn unprotect(&mut self, buf: &mut Vec<u8>) -> Result<(), String> {
        if buf.len() < 12 + SRTP_TAG_LEN {
            return Err("SRTP demasiado corto para unprotect".into());
        }
        let header_len = Self::rtp_header_len(&buf[..buf.len() - SRTP_TAG_LEN])?;
        let seq = u16::from_be_bytes([buf[2], buf[3]]);
        let ssrc = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]);

        let (roc, replay_ok) = {
            let state = self.rtp_states.entry(ssrc).or_default();
            let roc = Self::estimate_roc(state, seq);
            let idx = Self::packet_index(roc, seq);
            (roc, Self::check_replay_rtp(state, idx))
        };

        if !replay_ok {
            return Err("SRTP unprotect error: REPLAY_DETECTED".into());
        }

        let tag_start = buf.len() - SRTP_TAG_LEN;
        let (rtp_part, recv_tag) = buf.split_at(tag_start);

        let expected = compute_hmac_sha1(&self.srtp_auth_key, rtp_part, Some(&roc.to_be_bytes()))?;
        if !memcmp::eq(&expected[..SRTP_TAG_LEN], recv_tag) {
            log_error(
                &self.logger,
                &format!("[SRTP UNPROTECT ERROR] AUTH_FAIL ssrc={} seq={}", ssrc, seq),
            );
            return Err("SRTP unprotect error: AUTH_FAIL".into());
        }

        let iv = build_iv(&self.srtp_salt, ssrc, ((roc as u64) << 16) | (seq as u64));
        buf.truncate(tag_start);
        aes_ctr_in_place(&self.srtp_encr_key, &iv, &mut buf[header_len..])?;

        if let Some(state) = self.rtp_states.get_mut(&ssrc) {
            Self::update_replay_rtp(state, roc, seq);
        }

        Ok(())
    }

    /// Aplica protección SRTCP (RFC 3711 §3.4) a un paquete RTCP.
    /// Layout: header(8B sin cifrar) || payload_cifrado || (E|index)(4B) || tag(10B).
    pub fn protect_rtcp(&mut self, rtcp: &mut Vec<u8>) -> Result<(), String> {
        if rtcp.len() < 8 {
            return Err("RTCP demasiado corto".into());
        }
        let ssrc = u32::from_be_bytes([rtcp[4], rtcp[5], rtcp[6], rtcp[7]]);
        let index = {
            let state = self.rtcp_states.entry(ssrc).or_default();
            let idx = state.next_index & 0x7FFF_FFFF;
            state.next_index = state.next_index.wrapping_add(1) & 0x7FFF_FFFF;
            idx
        };

        let iv = build_iv(&self.srtcp_salt, ssrc, index as u64);
        aes_ctr_in_place(&self.srtcp_encr_key, &iv, &mut rtcp[8..])?;

        let index_field = (SRTCP_E_BIT | index).to_be_bytes();
        rtcp.extend_from_slice(&index_field);

        let tag = compute_hmac_sha1(&self.srtcp_auth_key, rtcp, None)?;
        rtcp.extend_from_slice(&tag[..SRTP_TAG_LEN]);
        Ok(())
    }

    /// Verifica integridad, anti-replay y descifra un paquete SRTCP.
    pub fn unprotect_rtcp(&mut self, buf: &mut Vec<u8>) -> Result<(), String> {
        let trailer_len = SRTCP_INDEX_LEN + SRTP_TAG_LEN;
        if buf.len() < 8 + trailer_len {
            return Err("SRTCP demasiado corto para unprotect".into());
        }
        let ssrc = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let tag_start = buf.len() - SRTP_TAG_LEN;
        let idx_start = tag_start - SRTCP_INDEX_LEN;

        let expected = compute_hmac_sha1(&self.srtcp_auth_key, &buf[..tag_start], None)?;
        if !memcmp::eq(&expected[..SRTP_TAG_LEN], &buf[tag_start..]) {
            return Err("SRTCP unprotect error: AUTH_FAIL".into());
        }

        let raw_idx = u32::from_be_bytes([
            buf[idx_start],
            buf[idx_start + 1],
            buf[idx_start + 2],
            buf[idx_start + 3],
        ]);
        let encrypted = (raw_idx & SRTCP_E_BIT) != 0;
        let index = raw_idx & 0x7FFF_FFFF;

        {
            let state = self.rtcp_states.entry(ssrc).or_default();
            if state.initialized {
                if index <= state.highest_index {
                    let diff = (state.highest_index - index) as u64;
                    if diff >= REPLAY_WINDOW_SIZE || (state.replay_mask & (1u64 << diff)) != 0 {
                        return Err("SRTCP unprotect error: REPLAY_DETECTED".into());
                    }
                }
            }
        }

        buf.truncate(idx_start);
        if encrypted {
            let iv = build_iv(&self.srtcp_salt, ssrc, index as u64);
            aes_ctr_in_place(&self.srtcp_encr_key, &iv, &mut buf[8..])?;
        }

        if let Some(state) = self.rtcp_states.get_mut(&ssrc) {
            if !state.initialized {
                state.initialized = true;
                state.highest_index = index;
                state.replay_mask = 1;
            } else if index > state.highest_index {
                let diff = (index - state.highest_index) as u64;
                state.replay_mask = if diff >= REPLAY_WINDOW_SIZE {
                    1
                } else {
                    (state.replay_mask << diff) | 1
                };
                state.highest_index = index;
            } else {
                let diff = (state.highest_index - index) as u64;
                if diff < REPLAY_WINDOW_SIZE {
                    state.replay_mask |= 1u64 << diff;
                }
            }
        }

        Ok(())
    }

    #[cfg(test)]
    fn init_vector(&self, ssrc: u32, roc: u32, seq: u16) -> [u8; 16] {
        build_iv(&self.srtp_salt, ssrc, ((roc as u64) << 16) | (seq as u64))
    }
}

/// Construye el IV RFC 3711 §4.1.1:
/// IV = (k_s << 16) XOR ((SSRC << 64) | (index << 16))
/// Los 2 bytes finales [14..16] quedan siempre en 0x0000 para el contador de bloques AES-CTR.
fn build_iv(session_salt: &[u8; 14], ssrc: u32, packet_index: u64) -> [u8; 16] {
    let mut iv = [0u8; 16];
    iv[0..14].copy_from_slice(session_salt);

    let ssrc_bytes = ssrc.to_be_bytes();
    for i in 0..4 {
        iv[4 + i] ^= ssrc_bytes[i];
    }

    // packet_index es de 48 bits en bytes [8..14]
    let idx_bytes = packet_index.to_be_bytes();
    for i in 0..6 {
        iv[8 + i] ^= idx_bytes[2 + i];
    }
    iv
}

fn aes_ctr_in_place(key: &[u8; 16], iv: &[u8; 16], data: &mut [u8]) -> Result<(), String> {
    if data.is_empty() {
        return Ok(());
    }
    let cipher = Cipher::aes_128_ctr();
    let mut crypter = Crypter::new(cipher, Mode::Encrypt, key, Some(iv))
        .map_err(|e| format!("AES CTR error: {:?}", e))?;
    crypter.pad(false);

    let mut out = vec![0u8; data.len() + cipher.block_size()];
    let mut n = crypter
        .update(data, &mut out)
        .map_err(|e| format!("AES CTR update: {:?}", e))?;
    n += crypter
        .finalize(&mut out[n..])
        .map_err(|e| format!("AES CTR finalize: {:?}", e))?;
    data.copy_from_slice(&out[..n]);
    Ok(())
}

/// RFC 3711 §4.3.1 KDF: AES-128-CTR sobre ceros usando IV = (master_salt << 16) XOR (label << 48).
fn derive_kdf_bytes(
    master_key: &[u8; 16],
    master_salt: &[u8; 14],
    label: u8,
    len: usize,
) -> Result<Vec<u8>, String> {
    let mut iv = [0u8; 16];
    iv[0..14].copy_from_slice(master_salt);
    iv[7] ^= label;
    let mut buf = vec![0u8; len];
    aes_ctr_in_place(master_key, &iv, &mut buf)?;
    Ok(buf)
}

fn derive_key_16(master_key: &[u8; 16], master_salt: &[u8; 14], label: u8) -> Result<[u8; 16], String> {
    let v = derive_kdf_bytes(master_key, master_salt, label, 16)?;
    let mut out = [0u8; 16];
    out.copy_from_slice(&v);
    Ok(out)
}

fn derive_key_20(master_key: &[u8; 16], master_salt: &[u8; 14], label: u8) -> Result<[u8; 20], String> {
    let v = derive_kdf_bytes(master_key, master_salt, label, 20)?;
    let mut out = [0u8; 20];
    out.copy_from_slice(&v);
    Ok(out)
}

fn derive_salt_14(master_key: &[u8; 16], master_salt: &[u8; 14], label: u8) -> Result<[u8; 14], String> {
    let v = derive_kdf_bytes(master_key, master_salt, label, 14)?;
    let mut out = [0u8; 14];
    out.copy_from_slice(&v);
    Ok(out)
}

fn compute_hmac_sha1(
    auth_key: &[u8; 20],
    data: &[u8],
    roc_be: Option<&[u8; 4]>,
) -> Result<[u8; 20], String> {
    let mut mac =
        HmacSha1::new_from_slice(auth_key).map_err(|e| format!("HMAC create error: {:?}", e))?;
    mac.update(data);
    if let Some(roc) = roc_be {
        mac.update(roc);
    }
    let result = mac.finalize().into_bytes();
    let mut out = [0u8; 20];
    out.copy_from_slice(&result[..20]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logger() -> Sender<LogMessage> {
        use std::sync::mpsc::channel;
        let (tx, _rx) = channel();
        tx
    }

    #[test]
    fn test_protect_unprotect() {
        let key = [0x11; 16];
        let salt = [0x22; 14];
        let mut sender = SrtpContext::new(&key, &salt, 0x12345678, logger()).unwrap();
        let mut receiver = SrtpContext::new(&key, &salt, 0x12345678, logger()).unwrap();

        let mut paquete = vec![
            0x80, 0x60, 0x00, 0x10, 0x00, 0x00, 0x00, 0x01, 0x12, 0x34, 0x56, 0x78, 0xDE, 0xAD,
            0xBE, 0xEF,
        ];
        let original_payload = paquete[12..].to_vec();

        sender.protect(&mut paquete).unwrap();
        assert_ne!(&paquete[12..paquete.len() - SRTP_TAG_LEN], &original_payload);

        receiver.unprotect(&mut paquete).unwrap();
        assert_eq!(&paquete[12..], &original_payload);
    }

    #[test]
    fn test_rejects_tampered_and_replay() {
        let key = [0x33; 16];
        let salt = [0x44; 14];
        let mut sender = SrtpContext::new(&key, &salt, 1, logger()).unwrap();
        let mut receiver = SrtpContext::new(&key, &salt, 1, logger()).unwrap();

        let mut pkt = vec![0x80, 0x60, 0x00, 0x01, 0, 0, 0, 1, 0, 0, 0, 1, 1, 2, 3, 4];
        sender.protect(&mut pkt).unwrap();

        let mut tampered = pkt.clone();
        tampered[12] ^= 0xFF;
        assert!(receiver.unprotect(&mut tampered).is_err());

        let mut replay = pkt.clone();
        assert!(receiver.unprotect(&mut pkt).is_ok());
        assert!(receiver.unprotect(&mut replay).is_err());
    }

    #[test]
    fn test_no_keystream_reuse_across_consecutive_packets() {
        let key = [0x55; 16];
        let salt = [0x66; 14];
        let mut sender = SrtpContext::new(&key, &salt, 42, logger()).unwrap();

        let payload = vec![0xAA; 64]; // 4 bloques AES
        let mut p1 = vec![0x80, 0x60, 0x00, 0x01, 0, 0, 0, 1, 0, 0, 0, 42];
        p1.extend_from_slice(&payload);
        let mut p2 = vec![0x80, 0x60, 0x00, 0x02, 0, 0, 0, 2, 0, 0, 0, 42];
        p2.extend_from_slice(&payload);

        sender.protect(&mut p1).unwrap();
        sender.protect(&mut p2).unwrap();

        // El bloque 1 de p1 (bytes 28..44) NO debe coincidir con el bloque 0 de p2 (bytes 12..28)
        assert_ne!(&p1[28..44], &p2[12..28]);
    }

    #[test]
    fn test_srtcp_roundtrip_and_replay() {
        let key = [0x77; 16];
        let salt = [0x88; 14];
        let mut sender = SrtpContext::new(&key, &salt, 99, logger()).unwrap();
        let mut receiver = SrtpContext::new(&key, &salt, 99, logger()).unwrap();

        let orig = vec![0x80, 0xC8, 0x00, 0x06, 0, 0, 0, 99, 1, 2, 3, 4, 5, 6, 7, 8];
        let mut pkt = orig.clone();
        sender.protect_rtcp(&mut pkt).unwrap();
        let mut replay = pkt.clone();

        receiver.unprotect_rtcp(&mut pkt).unwrap();
        assert_eq!(pkt, orig);
        assert!(receiver.unprotect_rtcp(&mut replay).is_err());
    }

    #[test]
    fn test_iv_layout_rfc3711() {
        let key = [1; 16];
        let salt = [2; 14];
        let ctx = SrtpContext::new(&key, &salt, 123, logger()).unwrap();
        let iv1 = ctx.init_vector(123, 0, 10);
        let iv2 = ctx.init_vector(123, 0, 11);
        let iv_other_ssrc = ctx.init_vector(456, 0, 10);

        assert_ne!(iv1, iv2);
        assert_ne!(iv1, iv_other_ssrc);
        // Los últimos 2 bytes son el contador de bloque (0x0000)
        assert_eq!(&iv1[14..16], &[0, 0]);
        assert_eq!(&iv2[14..16], &[0, 0]);
    }
}
