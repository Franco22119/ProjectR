use crate::app::ui_components::managers::connecting::errors::ConnectingManagerError;
use crate::components::connecting::agent::IceAgent;
use crate::components::sdp::{
    capabilities::CapacidadesLocales, oferta::crear_oferta, parse::parse_sdp,
    respuesta::crear_respuesta,
};
use crate::components::security::certificate::generate_ephemeral_dtls_cert;
use crate::components::security::dtls::DtlsConn;
use crate::components::security::fingerprint::{compute_fingerprint, parse_fingerprint_from_sdp};
use crate::components::srtp::context::SrtpContext;
use crate::config::{ClientConfig, ICEConfig, SDPConfig};
use crate::log::prelude::*;
use openssl::pkey::{PKey, Private};
use openssl::x509::X509;
use std::net::UdpSocket;

/// Manager encargado de manejar la conexión P2P utilizando ICE y SDP.
pub struct ConnectingManager {
    ice_agent: IceAgent,
    sdp_config: SDPConfig,
    cert_local: X509,
    key_local: PKey<Private>,
    fp_remote_expected: Option<String>,
}

impl ConnectingManager {
    /// Crea una nueva instancia del ConnectingManager.
    pub fn new(
        controlling: bool,
        ice_config: &ICEConfig,
        sdp_config: &SDPConfig,
        _client_config: &ClientConfig,
        log: Sender<LogMessage>,
    ) -> Result<Self, ConnectingManagerError> {
        let (cert, key) = generate_ephemeral_dtls_cert()
            .map_err(|e| ConnectingManagerError::CertError(format!("{:?}", e)))?;

        compute_fingerprint(&cert)
            .map_err(|e| ConnectingManagerError::CertError(format!("Fingerprint error: {}", e)))?;

        Ok(Self {
            ice_agent: IceAgent::new(controlling, ice_config, log)?,
            sdp_config: sdp_config.clone(),
            cert_local: cert,
            key_local: key,
            fp_remote_expected: None,
        })
    }

    // Genera una oferta SDP local utilizando el IceAgent
    pub fn generar_offer(&mut self) -> Result<String, ConnectingManagerError> {
        let ice_to_sdp = match self.ice_agent.local_to_sdp() {
            Some(sdp) => sdp,
            None => return Err(ConnectingManagerError::NoneLocalICESdp),
        };

        let capacidades = CapacidadesLocales::default();

        Ok(crear_oferta(
            &capacidades,
            &ice_to_sdp,
            &self.sdp_config,
            &self.cert_local,
        )?)
    }

    /// Genera una respuesta SDP local utilizando el IceAgent
    pub fn generar_answer(&mut self, host_offer: String) -> Result<String, ConnectingManagerError> {
        if self.ice_agent.is_controlling() {
            return Err(ConnectingManagerError::GeneratingAnswerAsControlling);
        }

        let ice_to_sdp = match self.ice_agent.local_to_sdp() {
            Some(sdp) => sdp,
            None => return Err(ConnectingManagerError::NoneLocalICESdp),
        };

        let capacidades = CapacidadesLocales::default();
        let oferta = parse_sdp(host_offer.as_str())?;

        let fp_remote = parse_fingerprint_from_sdp(&host_offer).map_err(|e| {
            ConnectingManagerError::CertError(format!("Fingerprint remoto inválido: {}", e))
        })?;
        self.fp_remote_expected = Some(fp_remote);

        Ok(crear_respuesta(
            &oferta,
            &capacidades,
            &ice_to_sdp,
            &self.sdp_config,
            &self.cert_local,
        )?)
    }

    /// Procesa una oferta SDP remota y actualiza el IceAgent.
    pub fn remote_from_offer(&mut self, remote_sdp: &str) -> Result<(), ConnectingManagerError> {
        self.ice_agent.remote_from_sdp(remote_sdp)?;

        let fp_remote = parse_fingerprint_from_sdp(remote_sdp).map_err(|e| {
            ConnectingManagerError::CertError(format!("Fingerprint remoto inválido: {}", e))
        })?;

        self.fp_remote_expected = Some(fp_remote);

        Ok(())
    }

    // Arranca la conexión y espera hasta que se complete.
    pub fn start_connection(
        &mut self,
    ) -> Result<(UdpSocket, SrtpContext, SrtpContext, DtlsConn), ConnectingManagerError> {
        self.ice_agent.checklist_new()?;
        self.ice_agent.start_listener()?;

        if self.ice_agent.is_controlling() {
            self.ice_agent.start_connectivity_checks()?;
        }

        self.ice_agent.wait_connect()?;

        let expected_fp = self.fp_remote_expected.as_deref().ok_or_else(|| {
            ConnectingManagerError::CertError(
                "Falta fingerprint remoto en SDP para verificar DTLS".to_string(),
            )
        })?;

        self.ice_agent
            .crear_data_socket(&self.cert_local, &self.key_local, Some(expected_fp))
            .map_err(ConnectingManagerError::from)
    }
}
