//! Remote telemetry module: optional local HTTP JSON endpoint serving live snapshots.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RemoteStatus {
    pub running: bool,
    pub bind_addr: String,
    pub port: u16,
    pub last_error: Option<String>,
}

pub struct RemoteServer {
    running: Arc<AtomicBool>,
    payload: Arc<RwLock<String>>,
    port: u16,
    last_error: Option<String>,
}

impl RemoteServer {
    pub fn new(port: u16) -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            payload: Arc::new(RwLock::new("{}".to_string())),
            port,
            last_error: None,
        }
    }

    pub fn start(&mut self, port: u16) {
        if self.running.load(Ordering::SeqCst) && self.port == port {
            return;
        }
        self.stop();
        self.port = port;
        let addr = format!("127.0.0.1:{}", port);
        let listener = match TcpListener::bind(&addr) {
            Ok(l) => l,
            Err(e) => {
                self.last_error = Some(format!("Failed to bind {}: {}", addr, e));
                return;
            }
        };
        let _ = listener.set_nonblocking(true);
        self.last_error = None;
        self.running.store(true, Ordering::SeqCst);

        let flag = Arc::clone(&self.running);
        let payload = Arc::clone(&self.payload);
        thread::spawn(move || {
            while flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let json = payload.read().map(|s| s.clone()).unwrap_or_else(|_| "{}".to_string());
                        handle_client(stream, &json);
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(120));
                    }
                    Err(_) => {
                        thread::sleep(Duration::from_millis(200));
                    }
                }
            }
        });
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn update_payload(&self, json: String) {
        if let Ok(mut guard) = self.payload.write() {
            *guard = json;
        }
    }

    pub fn status(&self) -> RemoteStatus {
        RemoteStatus {
            running: self.running.load(Ordering::SeqCst),
            bind_addr: format!("http://127.0.0.1:{}/metrics", self.port),
            port: self.port,
            last_error: self.last_error.clone(),
        }
    }
}

impl Drop for RemoteServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle_client(mut stream: TcpStream, json_body: &str) {
    let mut buf = [0u8; 512];
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let _ = stream.read(&mut buf);
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        json_body.len(),
        json_body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}
