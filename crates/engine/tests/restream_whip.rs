//! What Restream gets at its WHIP address, whose path is the only secret (ACC-04).
//! Linux only for now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

use common::*;
use twinframe_core::{Destination, Layout::Horizontal, Service, Settings};
use twinframe_engine::OutputError;

#[test]
fn offers_h264_and_opus_without_a_token() {
    let (core, mut engine, _) = start("restream_whip");
    let mut settings = Settings {
        destinations: vec![Destination {
            id: 1,
            name: "Test".into(),
            layout: Horizontal,
            service: Service::RestreamWhip,
            custom_server: String::new(),
            enabled: true,
            account: false,
            second_id: None,
        }],
        ..Settings::default()
    };
    settings.horizontal.quality = 480;
    assert_eq!(settings.validate(), Ok(()));
    let missing = engine.start_stream(1, &settings, " ");
    assert!(matches!(missing, Err(OutputError::NoAddress)));

    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/secret", server.local_addr().unwrap());
    let request = thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut request = Vec::new();
        let mut part = [0; 4096];
        while let Ok(length @ 1..) = stream.read(&mut part) {
            request.extend_from_slice(&part[..length]);
        }
        let _ = stream.write_all(b"HTTP/1.1 503 X\r\nContent-Length: 0\r\n\r\n");
        String::from_utf8(request).unwrap()
    });
    engine.start_stream(1, &settings, &address).unwrap();
    wait_until_gone(&mut engine, |_| true);
    let request = request.join().unwrap();
    assert!(request.starts_with("POST /secret "), "{request}");
    let request = request.to_lowercase();
    assert!(!request.contains("authorization:"), "{request}");
    assert!(request.contains("rtpmap:96 h264/90000"), "{request}");
    assert!(request.contains("opus/48000"), "{request}");
    drop(engine);
    drop(core);
}
