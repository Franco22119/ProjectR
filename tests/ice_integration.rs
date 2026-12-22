use projectr::components::connecting::agent::IceAgent;
use projectr::config::ICEConfig;
use projectr::config::LogConfig;
use projectr::log::logger::Logger;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

// Prueba de integración ICE con dos agentes.
// Intercambian SDP, crean checklists, inician sus listeners y realizan connectivity checks.
// Si finalizan ambos agentes, crean sockets de datos y prueban comunicación UDP bidireccional por texto.
#[test]
fn test_ice_two_agentes() {
    println!("=== INICIANDO TEST ICE SIMPLE ===");

    let logger = Logger::new(&LogConfig::default());

    // === PASO 1: CREAR AGENTES ===
    let controlling_agent = Arc::new(Mutex::new(
        IceAgent::new(true, &ICEConfig::default(), logger.sender()).unwrap(),
    ));
    let controlled_agent = Arc::new(Mutex::new(
        IceAgent::new(false, &ICEConfig::default(), logger.sender()).unwrap(),
    ));

    println!("Agentes creados");

    // === PASO 2: INTERCAMBIAR SDP ===
    {
        let controlling_sdp = controlling_agent.lock().unwrap().local_to_sdp().unwrap();
        let controlled_sdp = controlled_agent.lock().unwrap().local_to_sdp().unwrap();

        println!("\n--- SDP Controlling ---");
        println!("{}", controlling_sdp);
        println!("--- SDP Controlled ---");
        println!("{}", controlled_sdp);

        // Parsear SDPs
        controlling_agent
            .lock()
            .unwrap()
            .remote_from_sdp(&controlled_sdp)
            .unwrap();
        controlled_agent
            .lock()
            .unwrap()
            .remote_from_sdp(&controlling_sdp)
            .unwrap();
    }

    println!("SDPs intercambiados");

    // === PASO 3: CREAR CHECKLISTS ===
    controlling_agent.lock().unwrap().checklist_new().unwrap();
    controlled_agent.lock().unwrap().checklist_new().unwrap();
    println!("Checklists creadas");

    // === PASO 4: INICIAR LISTENERS ===
    controlling_agent.lock().unwrap().start_listener().unwrap();
    controlled_agent.lock().unwrap().start_listener().unwrap();
    println!("Listeners iniciados");

    thread::sleep(Duration::from_millis(100));

    // === PASO 5: INICIAR CONNECTIVITY CHECKS ===
    controlling_agent
        .lock()
        .unwrap()
        .start_connectivity_checks()
        .unwrap();

    // === PASO 6: MONITOREAR FINAL CON THREADS ===
    println!("Monitoreando ICE final...");

    let controlling_clone = Arc::clone(&controlling_agent);
    let controlled_clone = Arc::clone(&controlled_agent);

    let controlling_handle =
        thread::spawn(move || controlling_clone.lock().unwrap().wait_connect());

    let controlled_handle = thread::spawn(move || controlled_clone.lock().unwrap().wait_connect());

    let mut controlling_done = false;
    let mut controlled_done = false;

    if let Ok(res) = controlling_handle.join() {
        match res {
            Ok(b) => controlling_done = b,
            Err(e) => println!("Controlling falló ICE: {}", e),
        }
    }

    if let Ok(res) = controlled_handle.join() {
        match res {
            Ok(b) => controlled_done = b,
            Err(e) => println!("Controlled falló ICE: {}", e),
        }
    }

    // === PASO 7: VERIFICAR RESULTADOS ===
    println!("\n=== RESULTADOS FINALES ===");

    if controlling_done {
        println!("Controlling completó ICE!");
    } else {
        println!("Controlling no completó");
    }

    if controlled_done {
        println!("Controlled completó ICE!");
    } else {
        println!("Controlled no completó");
    }

    // === PASO 8: CREAR SOCKETS DE DATOS ===
    use openssl::asn1::Asn1Time;
    use openssl::hash::MessageDigest;
    use openssl::pkey::PKey;
    use openssl::rsa::Rsa;
    use openssl::x509::X509Builder;
    use openssl::x509::X509NameBuilder;

    let rsa = Rsa::generate(2048).unwrap();
    let pkey = PKey::from_rsa(rsa).unwrap();

    let mut name_builder = X509NameBuilder::new().unwrap();
    name_builder
        .append_entry_by_text("CN", "localhost")
        .unwrap();
    let name = name_builder.build();

    let mut builder = X509Builder::new().unwrap();
    builder.set_version(2).unwrap();
    builder.set_subject_name(&name).unwrap();
    builder.set_issuer_name(&name).unwrap();
    builder.set_pubkey(&pkey).unwrap();
    let not_before = Asn1Time::days_from_now(0).unwrap();
    let not_after = Asn1Time::days_from_now(365).unwrap();
    builder.set_not_before(&not_before).unwrap();
    builder.set_not_after(&not_after).unwrap();
    builder.sign(&pkey, MessageDigest::sha256()).unwrap();
    let cert = builder.build();

    let fp = projectr::components::security::fingerprint::compute_fingerprint(&cert).unwrap();
    let fp_c = fp.clone();
    let fp_s = fp;
    let cert_c = cert.clone();
    let key = pkey.clone();
    let t1 = thread::spawn(move || {
        if controlling_done {
            let (socket, _srtp_send, _srtp_recv, _) = controlling_agent
                .lock()
                .unwrap()
                .crear_data_socket(&cert_c, &key, Some(&fp_c))
                .unwrap();
            println!(
                "Controlling data socket: {:?}",
                socket.local_addr().unwrap()
            );
            Some(socket)
        } else {
            None
        }
    });

    let t2 = thread::spawn(move || {
        if controlled_done {
            let (socket, _srtp_send, _srtp_recv, _) = controlled_agent
                .lock()
                .unwrap()
                .crear_data_socket(&cert, &pkey, Some(&fp_s))
                .unwrap();
            println!("Controlled data socket: {:?}", socket.local_addr().unwrap());
            Some(socket)
        } else {
            None
        }
    });

    // === PASO 9: COMUNICACIÓN UDP ===
    if controlling_done && controlled_done {
        println!("\n=== PRUEBA DE COMUNICACIÓN ===");

        let controlling_socket = t1.join().unwrap().unwrap();
        let controlled_socket = t2.join().unwrap().unwrap();

        let mensaje = "¡Hola desde controlling!";
        controlling_socket.send(mensaje.as_bytes()).unwrap();
        println!("Controlling envió: '{}'", mensaje);

        let mut buffer = [0u8; 1024];
        let (size, from) = controlled_socket.recv_from(&mut buffer).unwrap();
        let mensaje_recibido = String::from_utf8_lossy(&buffer[..size]);
        println!("Controlled recibió de {}: '{}'", from, mensaje_recibido);
        assert_eq!(mensaje, mensaje_recibido);

        let respuesta = "¡Hola desde controlled!";
        controlled_socket.send(respuesta.as_bytes()).unwrap();
        println!("Controlled respondió: '{}'", respuesta);

        let (size, from) = controlling_socket.recv_from(&mut buffer).unwrap();
        let respuesta_recibida = String::from_utf8_lossy(&buffer[..size]);
        println!("Controlling recibió de {}: '{}'", from, respuesta_recibida);
        assert_eq!(respuesta, respuesta_recibida);

        println!("Comunicación bidireccional exitosa!");
    }

    assert!(
        controlling_done && controlled_done,
        "Los dos agentes deberían completar ICE"
    );
}
