#[cfg(test)]
mod test_camera_encoder_decoder {
    use projectr::components::decoder::decode::NaluDecoder;
    use projectr::components::encoded::cam::CamConfig;
    use projectr::components::encoded::encoder::H264Encoder;
    use projectr::config::EncoderConfig;
    use opencv::prelude::*;

    #[test]
    fn test_camera_encode_decode() {
        println!("Test integración cámara → encoder → decoder");

        // Inicializar camara
        let encoder_config = EncoderConfig::default();
        let cam_test = CamConfig::new(&encoder_config);
        let mut cam = match cam_test {
            Ok(cam) => cam,
            // Caso donde si no hay camara para el test, se omite el test
            Err(e) => {
                println!("Error al inicializar la cámara: {:?}", e);
                return;
            }
        };
        // Inicializamos encoder y decoder
        let mut encoder = H264Encoder::new(&encoder_config).unwrap();
        let mut decoder = NaluDecoder::new().unwrap();

        let max_frames = 15;
        let mut frames_decoded = 0;
        let mut frame = Mat::default();

        for i in 0..max_frames {
            // Capturamos frame de la cámara
            cam.read(&mut frame).unwrap();
            let (yuv_frame, yuv_w, yuv_h) = imagen_yuv_i420(&frame);
            println!("Frame capturado de la cámara: {}", i + 1);

            // Codificamos el frame
            let encoded_nalus = encoder.encode(&yuv_frame, yuv_w, yuv_h).unwrap();
            println!("Frame codificado en {} NALUs", encoded_nalus.len());

            // Decodificamos los NALUs
            let decoded_frames = decoder.decodificador(&encoded_nalus).unwrap();
            if decoded_frames.is_some() {
                println!("Frame decodificado correctamente");
                frames_decoded += 1;
            } else {
                println!("No se obtuvo frame decodificado");
            }
        }

        println!("Frames decodificados correctamente: {}", frames_decoded);
        assert!(frames_decoded == max_frames);
    }

    use opencv::imgproc;
    fn imagen_yuv_i420(mat_bgr: &Mat) -> (Vec<u8>, usize, usize) {
        let mut mat_i420 = Mat::default();

        imgproc::cvt_color_def(mat_bgr, &mut mat_i420, imgproc::COLOR_BGR2YUV_I420).unwrap();

        let w = mat_bgr.cols() as usize;
        let h = mat_bgr.rows() as usize;

        let bytes = mat_i420.data_bytes().unwrap();

        (bytes.to_vec(), w, h)
    }
}
