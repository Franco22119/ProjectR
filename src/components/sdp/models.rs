#[derive(Debug, Clone, Default)]
pub struct Sdp {
    pub version: Option<String>,          // v=
    pub origen: Option<String>,           // o=
    pub nombre_session: Option<String>,   // s=
    pub tiempo: Option<String>,           // t=
    pub conexion: Option<String>,         // c=
    pub bundle_mids: Vec<String>,         // a=group:BUNDLE ...
    pub medias: Vec<Media>,               // m=...
    pub dtls_fingerprint: Option<String>, // a=fingerprint:
    pub dtls_setup: Option<String>,       // a=setup:actpass/active/passive
    pub ice_ufrag: Option<String>,        // a=ice-ufrag:
    pub ice_pwd: Option<String>,          // a=ice-pwd:
    pub ice_options_trickle: bool,
    pub ice_candidates: Vec<String>, // a=candidate:...

    pub end_of_candidates: bool, // a=end-of-candidates
}

#[derive(Debug, Clone, Default)]
pub struct Media {
    pub tipo: String,
    pub puerto: String,
    pub proto: String,
    pub pts: Vec<u16>,
    pub mid: Option<String>,
    pub rtpmap: Vec<RtpMap>,
    pub fmtp: Vec<Fmtp>,
    pub rtcp_mux: bool,
    pub direccion: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RtpMap {
    pub pt: u16,
    pub nombre: String,
    pub reloj: u32,
}

#[derive(Debug, Clone)]
pub struct Fmtp {
    pub pt: u16,
    pub params: String,
}
