use projectr::app::ui_components::main_ui::events::Event;
use projectr::app::ui_components::managers::session_handler::handler::SessionHandler;
use projectr::app::ui_components::managers::session_handler::sender::SenderCommand;
use projectr::app::ui_components::media_ui::media_event::MediaEvent;
use projectr::config::SessionHandlerConfig;
use projectr::log::prelude::*;
use std::net::UdpSocket;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn test_session_handler_integracion() {
    // Canales de log, main y video dummys
    let (log_tx, _log_rx) = mpsc::channel::<LogMessage>();
    let (main_tx, _main_rx) = mpsc::channel::<Event>();
    let (video_tx, video_rx) = mpsc::channel::<MediaEvent>();

    let socket_a = UdpSocket::bind("127.0.0.1:60000").unwrap();
    let socket_b = UdpSocket::bind("127.0.0.1:60001").unwrap();

    socket_a.connect("127.0.0.1:60001").unwrap();
    socket_b.connect("127.0.0.1:60000").unwrap();

    let mut handler_a = inicializar_handler(
        log_tx.clone(),
        main_tx.clone(),
        video_tx.clone(),
        socket_a,
        true,
    );
    let mut handler_b = inicializar_handler(
        log_tx.clone(),
        main_tx.clone(),
        video_tx.clone(),
        socket_b,
        false,
    );

    let fake_bytes = vec![0x45, 0x52, 0x54, 0x50];

    // Mandamos unos 100 frames desde A a B
    for _ in 0..100 {
        let _ = handler_a.send_command(SenderCommand::SendFrames(vec![fake_bytes.clone()]));
    }

    for _ in 0..100 {
        match video_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(event) => {
                if let MediaEvent::FrameToDecode(frame, _ts) = event {
                    assert_eq!(frame, fake_bytes);
                }
            }
            Err(e) => {
                panic!("No se recibieron VideoEvents en el tiempo esperado: {}", e);
            }
        }
    }

    // Apagamos
    handler_a.shutdown();
    handler_b.shutdown();
}

fn inicializar_handler(
    log_tx: Sender<LogMessage>,
    main_tx: Sender<Event>,
    video_tx: Sender<MediaEvent>,
    socket: UdpSocket,
    is_a: bool,
) -> SessionHandler {
    let config = SessionHandlerConfig::default();

    let mut handler_a =
        SessionHandler::new_without_dtls(&config, main_tx, log_tx.clone(), "test-cname".into());

    let (send_key, send_salt, recv_key, recv_salt) = if is_a {
        ([1u8; 16], [2u8; 14], [3u8; 16], [4u8; 14])
    } else {
        ([3u8; 16], [4u8; 14], [1u8; 16], [2u8; 14])
    };
    let ssrc = 1234u32;
    let srtp_send = projectr::components::srtp::context::SrtpContext::new(
        &send_key,
        &send_salt,
        ssrc,
        log_tx.clone(),
    )
    .unwrap();
    let srtp_recv = projectr::components::srtp::context::SrtpContext::new(
        &recv_key,
        &recv_salt,
        ssrc,
        log_tx.clone(),
    )
    .unwrap();
    handler_a
        .create_session(
            socket,
            std::sync::Arc::new(std::sync::Mutex::new(srtp_send)),
            std::sync::Arc::new(std::sync::Mutex::new(srtp_recv)),
        )
        .unwrap();
    handler_a.connect_and_run(video_tx).unwrap();
    handler_a
}
