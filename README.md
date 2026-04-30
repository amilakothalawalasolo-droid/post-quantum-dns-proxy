# Hybrid Post-Quantum DNSSEC Gateway

A robust, multi-threaded DNS reverse-proxy gateway written in Rust. This project successfully mitigates the UDP fragmentation crisis introduced by massive Post-Quantum Cryptography (PQC) signatures (like NIST's CRYSTALS-Dilithium and Falcon) in DNSSEC by intelligently forcing a TCP fallback mechanism.

## 🧠 The Big Picture (Why this exists)

Right now, the internet relies on RSA and ECC encryption. But with cryptanalytically relevant quantum computers (CRQCs) on the horizon, these old methods are becoming vulnerable to "Store Now, Decrypt Later" attacks. Moving to Post-Quantum Cryptography (PQC) is the standard fix.

**The Problem:** PQC signatures are huge. Standard DNS operates on UDP, which is fast but can only safely handle around 512 to 1232 bytes. PQC signatures (often >2500 bytes) cause IP fragmentation, frequent packet drops, and complete DNS resolution failure.

**The Solution:** This Rust gateway intercepts incoming UDP queries. When it realizes the PQC-signed response is going to be too big for UDP, it intentionally stops the payload. Following **RFC 1035**, it flips the Truncation (`TC`) bit to `1` in the DNS header, forcing the client to reconnect over a reliable, high-capacity TCP channel. Once the TCP connection is established, it signs the payload using `liboqs` (Falcon-512 / Dilithium2) and safely delivers it.

## 🏗️ Architecture Flow
```text
+----------------+       UDP (Query)            +----------------------+
|                | ---------------------------> |                      |
|   DNS Client   |       UDP (Truncated)        |   PQC DNS Gateway    |
|   (Resolver)   | <--------------------------- |   (Rust Daemon)      |
|                |         TC Bit = 1           |                      |
| dig @127.0.0.1 |                              | [Falcon / Dilithium] |
|                |       TCP (Fallback)         |                      |
|                | ---------------------------> |                      |
+----------------+ <--------------------------- +----------------------+
                     TCP (PQC Signed Payload)             |  ^
                                                          |  | UDP Port 53
                                               Raw DNS    |  | (Upstream)
                                                          v  |
                                                +------------------+
                                                |                  |
                                                |  BIND9 Master    |
                                                |  (Authoritative) |
                                                |                  |
                                                +------------------+


⚡ Performance Benchmarks

- Built-in benchmarking records the cryptographic overhead during the TCP stage:
- CRYSTALS-Dilithium2: ~339µs (Extremely fast computation, but larger bandwidth footprint).
- Falcon-512: ~816µs (Slower computation due to floating-point arithmetic, but highly compact signature).

🛠️ Prerequisites

- Rust & Cargo (Latest stable version)
- liboqs (Open Quantum Safe library must be installed on the system)
- BIND9 (Or any authoritative upstream DNS server)

🚀 Installation & Setup

1. Clone the repository:

git clone https://github.com/amilakothalawalasolo-droid/post-quantum-dns-proxy.git
cd pqc-dns-gateway

2. Configure the Gateway:

Create a config.toml file in the root directory:

upstream_ip = "192.168.xxx.xxx"
upstream_port = "53"
listen_port = "5353"

3. Build for Release:

cargo build --release

💻 Running as a Systemd Service (Production)

To run the gateway persistently in the background:

1. Create a service file: sudo nano /etc/systemd/system/pqc-gateway.service
2. Add the following (adjust paths to your environment):

[Unit]
Description=Post-Quantum DNS Gateway Service
After=network.target

[Service]
# IMPORTANT: Replace '/path/to/your/pqc-dns-gateway' with your actual clone directory
WorkingDirectory=/path/to/your/pqc-dns-gateway
ExecStart=/path/to/your/pqc-dns-gateway/target/release/pqc_gateway
Restart=always

# Change 'root' to your actual Linux user if not running as root
User=root

[Install]
WantedBy=multi-user.target

3. Enable and start the daemon:

sudo systemctl daemon-reload
sudo systemctl enable pqc-gateway
sudo systemctl start pqc-gateway

🧪 Testing the Gateway

Use dig to simulate a client query. The gateway will instantly trigger the UDP truncation and force a TCP retry.

dig @127.0.0.1 -p 5353 bank.ak +dnssec

Check the live cryptographic processing logs:

tail -f gateway.log

📝 License

This project is licensed under the MIT License.




