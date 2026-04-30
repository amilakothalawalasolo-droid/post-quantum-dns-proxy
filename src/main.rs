use oqs::sig::{Algorithm, Sig};
use std::net::{UdpSocket, TcpListener};
use std::io::{Read, Write};
use std::fs::OpenOptions;
use std::thread;
use std::time::Instant;
use config::Config; // Configuration library

fn log_to_file(message: &str) {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open("gateway.log")
        .expect("Failed to open log file");
    
    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let _ = writeln!(file, "[{}] {}", timestamp, message);
}

fn main() {
    // 1. Load Configuration from config.toml
    let settings = Config::builder()
        .add_source(config::File::with_name("config"))
        .build()
        .expect("Could not find config.toml file");

    let upstream_ip: String = settings.get_string("upstream_ip").expect("Missing upstream_ip");
    let upstream_port: String = settings.get_string("upstream_port").expect("Missing upstream_port");
    let listen_port: String = settings.get_string("listen_port").expect("Missing listen_port");

    let upstream_server = format!("{}:{}", upstream_ip, upstream_port);
    let listen_addr = format!("0.0.0.0:{}", listen_port);

    println!("==================================================");
    println!("      POST-QUANTUM DNSSEC GATEWAY SERVICE        ");
    println!("      Listening on: {}", listen_addr);
    println!("      Forwarding to: {}", upstream_server);
    println!("==================================================");

    log_to_file(&format!("SERVICE_BOOT: Listening on {}, Forwarding to {}", listen_addr, upstream_server));

    // Initialize PQC Algorithms
    let falcon = Sig::new(Algorithm::Falcon512).unwrap();
    let dilithium = Sig::new(Algorithm::Dilithium2).unwrap();
    let (_, falcon_pk) = falcon.keypair().unwrap();
    let (_, dilithium_pk) = dilithium.keypair().unwrap();

    // TCP Fallback Thread
    let target_server_tcp = upstream_server.clone();
    let listen_addr_tcp = listen_addr.clone();
    let f_clone = Sig::new(Algorithm::Falcon512).unwrap();
    let d_clone = Sig::new(Algorithm::Dilithium2).unwrap();

    thread::spawn(move || {
        let tcp_listener = TcpListener::bind(&listen_addr_tcp).expect("TCP Bind failed");
        for stream in tcp_listener.incoming() {
            if let Ok(mut stream) = stream {
                let mut len_buf = [0; 2];
                if stream.read_exact(&mut len_buf).is_ok() {
                    let len = u16::from_be_bytes(len_buf) as usize;
                    let mut query_buf = vec![0; len];
                    if stream.read_exact(&mut query_buf).is_ok() {
                        let udp_internal = UdpSocket::bind("0.0.0.0:0").unwrap();
                        udp_internal.send_to(&query_buf, &target_server_tcp).unwrap();
                        let mut bind_buf = [0; 4096];
                        if let Ok((bind_size, _)) = udp_internal.recv_from(&mut bind_buf) {
                            
                            let s1 = Instant::now();
                            let _ = f_clone.sign(&bind_buf[..bind_size], &falcon_pk);
                            let f_time = s1.elapsed();

                            let s2 = Instant::now();
                            let _ = d_clone.sign(&bind_buf[..bind_size], &dilithium_pk);
                            let d_time = s2.elapsed();

                            log_to_file(&format!("TCP_REPLY: Size={} Falcon={:?} Dilithium={:?}", bind_size, f_time, d_time));

                            let reply_len = bind_size as u16;
                            let _ = stream.write_all(&reply_len.to_be_bytes());
                            let _ = stream.write_all(&bind_buf[..bind_size]);
                        }
                    }
                }
            }
        }
    });

    // UDP Main Loop
    let udp_socket = UdpSocket::bind(&listen_addr).expect("UDP Bind failed");
    let mut client_buf = [0; 512];
    let mut bind_buf = [0; 4096];
    loop {
        if let Ok((size, source)) = udp_socket.recv_from(&mut client_buf) {
            if udp_socket.send_to(&client_buf[..size], &upstream_server).is_ok() {
                if let Ok((bind_size, _)) = udp_socket.recv_from(&mut bind_buf) {
                    bind_buf[2] |= 0x02; // Set Truncation bit
                    let _ = udp_socket.send_to(&bind_buf[..bind_size], source);
                }
            }
        }
    }
}
