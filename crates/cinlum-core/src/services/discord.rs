#[cfg(target_os = "macos")]
mod imp {
    use serde_json::json;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::sync::Mutex;

    pub struct DiscordRpc {
        socket: Mutex<Option<UnixStream>>,
    }

    impl DiscordRpc {
        pub fn new() -> Self {
            Self {
                socket: Mutex::new(None),
            }
        }

        fn connect_if_needed(&self) -> Option<()> {
            // Forks must use their own Discord registration. Presence stays off
            // until the user supplies a Cinlum application ID; no upstream ID ships.
            let application_id = std::env::var("CINLUM_DISCORD_APP_ID").ok()?;
            if application_id.is_empty() || !application_id.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let mut guard = self.socket.lock().unwrap();
            if guard.is_some() {
                return Some(());
            }
            let tmp = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".into());
            for i in 0..10 {
                let path = format!("{}/discord-ipc-{}", tmp.trim_end_matches('/'), i);
                if let Ok(mut stream) = UnixStream::connect(&path) {
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(500)));
                    let _ = stream.set_write_timeout(Some(std::time::Duration::from_millis(500)));
                    let handshake = json!({
                        "v": 1,
                        "client_id": application_id,
                    });
                    if write_frame(&mut stream, 0, &handshake.to_string()).is_ok() {
                        let _ = read_frame(&mut stream);
                        *guard = Some(stream);
                        return Some(());
                    }
                }
            }
            None
        }

        pub fn update_presence(
            &self,
            title: &str,
            subtitle: Option<&str>,
            is_playing: bool,
            remaining_secs: Option<i64>,
        ) {
            if self.connect_if_needed().is_none() {
                return;
            }
            let mut guard = self.socket.lock().unwrap();
            if let Some(stream) = guard.as_mut() {
                let now = crate::services::library_cache::now_seconds();
                let mut activity = json!({
                    "details": title,
                    "state": subtitle.unwrap_or(if is_playing { "Watching on Cinlum" } else { "Paused" }),
                    "type": 3,
                    "assets": {
                        "large_image": "cinlum_icon",
                        "large_text": "Cinlum for macOS"
                    }
                });
                if is_playing
                    && let Some(rem) = remaining_secs
                    && rem > 0
                {
                    activity["timestamps"] = json!({ "end": now + rem });
                }
                let payload = json!({
                    "cmd": "SET_ACTIVITY",
                    "args": {
                        "pid": std::process::id(),
                        "activity": activity,
                    },
                    "nonce": uuid::Uuid::new_v4().to_string(),
                });
                if write_frame(stream, 1, &payload.to_string()).is_err() {
                    *guard = None;
                }
            }
        }

        pub fn clear_presence(&self) {
            let mut guard = self.socket.lock().unwrap();
            if let Some(stream) = guard.as_mut() {
                let payload = json!({
                    "cmd": "SET_ACTIVITY",
                    "args": {
                        "pid": std::process::id(),
                        "activity": serde_json::Value::Null,
                    },
                    "nonce": uuid::Uuid::new_v4().to_string(),
                });
                let _ = write_frame(stream, 1, &payload.to_string());
            }
        }
    }

    impl Default for DiscordRpc {
        fn default() -> Self {
            Self::new()
        }
    }

    fn write_frame(stream: &mut UnixStream, opcode: u32, payload: &str) -> std::io::Result<()> {
        let bytes = payload.as_bytes();
        let mut header = [0u8; 8];
        header[0..4].copy_from_slice(&opcode.to_le_bytes());
        header[4..8].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        stream.write_all(&header)?;
        stream.write_all(bytes)?;
        stream.flush()
    }

    fn read_frame(stream: &mut UnixStream) -> std::io::Result<String> {
        let mut header = [0u8; 8];
        stream.read_exact(&mut header)?;
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let mut buf = vec![0u8; len.min(65536)];
        stream.read_exact(&mut buf)?;
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    #[derive(Default)]
    pub struct DiscordRpc;

    impl DiscordRpc {
        pub fn new() -> Self {
            Self
        }

        pub fn update_presence(
            &self,
            _title: &str,
            _subtitle: Option<&str>,
            _is_playing: bool,
            _remaining_secs: Option<i64>,
        ) {
        }

        pub fn clear_presence(&self) {}
    }
}

pub use imp::DiscordRpc;
