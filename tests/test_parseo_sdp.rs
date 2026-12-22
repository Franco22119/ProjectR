use projectr::components::sdp::parse::parse_sdp;

const SDP_MIN: &str = "\
    v=0
    o=- 123 0 IN IP4 0.0.0.0
    s=ProjectR
    t=0 0
    a=group:BUNDLE 0
    m=video 9 UDP/TLS/RTP/SAVPF 97
    a=mid:0
    a=rtpmap:97 H264/90000
    a=fmtp:97 profile-level-id=42e01f;level-asymmetry-allowed=1
    a=rtcp-mux
    a=sendonly
    a=fingerprint:sha-256 3
    a=setup:actpass
    a=ice-ufrag:1
    a=ice-pwd:2
    a=candidate: 1 1 udp 2122260223 192.0.2.1 54400 typ host
    a=end-of-candidates
    ";

#[test]
fn parseo_header_basico() {
    let sdp = parse_sdp(SDP_MIN).unwrap();
    assert_eq!(sdp.version.as_deref(), Some("0"));
    assert!(sdp.origen.as_deref().unwrap().starts_with("- 123 "));
    assert_eq!(sdp.nombre_session.as_deref(), Some("ProjectR"));
    assert_eq!(sdp.tiempo.as_deref(), Some("0 0"));
}

//con algun error estamos bien
#[test]
fn parseo_pt_invalido_error() {
    let sdp = "v=0\ns=-\n\
            m=video 9 UDP/TLS/RTP/SAVPF noventa_y_siete\n";
    let err = parse_sdp(sdp).unwrap_err();
    let msg = format!("{err:?}");
    assert!(msg.contains("LineaIncorrecta"));
}
