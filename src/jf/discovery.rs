//! LAN server discovery: Jellyfin answers the UDP broadcast
//! "Who is JellyfinServer?" on port 7359 with a small JSON blob.

use super::models::DiscoveredServer;
use std::net::UdpSocket;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Discovery {
    pub found: Vec<DiscoveredServer>,
    pub searching: bool,
}

pub type Shared = Arc<Mutex<Discovery>>;

/// Broadcast a few times over `secs` seconds, collecting replies into `state`.
pub fn run(state: Shared, secs: u64, wake: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        state.lock().unwrap().searching = true;
        wake();
        let sock = match UdpSocket::bind("0.0.0.0:0") {
            Ok(s) => s,
            Err(_) => {
                state.lock().unwrap().searching = false;
                return;
            }
        };
        let _ = sock.set_broadcast(true);
        let _ = sock.set_read_timeout(Some(Duration::from_millis(400)));
        let deadline = Instant::now() + Duration::from_secs(secs);
        let mut last_send = Instant::now() - Duration::from_secs(10);
        let mut buf = [0u8; 2048];
        while Instant::now() < deadline {
            if last_send.elapsed() > Duration::from_secs(2) {
                let _ = sock.send_to(b"Who is JellyfinServer?", "255.255.255.255:7359");
                last_send = Instant::now();
            }
            if let Ok((n, _from)) = sock.recv_from(&mut buf) {
                if let Ok(s) = serde_json::from_slice::<DiscoveredServer>(&buf[..n]) {
                    let mut st = state.lock().unwrap();
                    if !st.found.iter().any(|f| f.id == s.id) {
                        st.found.push(s);
                        drop(st);
                        wake();
                    }
                }
            }
        }
        state.lock().unwrap().searching = false;
        wake();
    });
}
