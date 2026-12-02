//! Persistent settings and saved sign-ins, stored as JSON in the platform's
//! config directory (XDG on Linux, %APPDATA% on Windows, Application Support on macOS).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SavedUser {
    pub id: String,
    pub name: String,
    pub token: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SavedServer {
    pub id: String,
    pub name: String,
    pub url: String,
    pub version: String,
    pub users: Vec<SavedUser>,
    pub last_user: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SubMode {
    Off,
    #[default]
    WhenNeeded,
    Always,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SubSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hwdec {
    /// Hardware decoding, copied back to system memory: works on every GPU combination.
    #[default]
    AutoCopy,
    /// Zero-copy interop: fastest, but needs the decoder and renderer on the same GPU.
    Auto,
    Off,
}

impl Hwdec {
    pub fn mpv(self) -> &'static str {
        match self {
            Hwdec::AutoCopy => "auto-copy-safe",
            Hwdec::Auto => "auto-safe",
            Hwdec::Off => "no",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Prefs {
    /// 0 = original (direct play), otherwise a bitrate cap in bits/s.
    pub max_bitrate: i64,
    pub remote_bitrate: i64,
    pub play_next: bool,
    pub skip_intro: bool,
    pub skip_secs: u32,
    /// ISO-639 code, or "" for the file's default track.
    pub audio_lang: String,
    pub sub_lang: String,
    pub sub_mode: SubMode,
    pub sub_size: SubSize,
    pub hwdec: Hwdec,
    pub list_view: bool,
    pub volume: f64,
    pub show_continue: bool,
    pub show_latest: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            max_bitrate: 0,
            remote_bitrate: 8_000_000,
            play_next: true,
            skip_intro: false,
            skip_secs: 10,
            audio_lang: String::new(),
            sub_lang: "eng".into(),
            sub_mode: SubMode::WhenNeeded,
            sub_size: SubSize::Medium,
            hwdec: Hwdec::AutoCopy,
            list_view: false,
            volume: 100.0,
            show_continue: true,
            show_latest: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Config {
    pub device_id: String,
    pub servers: Vec<SavedServer>,
    pub active_server: Option<String>,
    pub prefs: Prefs,
}

pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(a) = std::env::var_os("APPDATA") {
            return PathBuf::from(a).join("Kino");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join("Library/Application Support/Kino");
        }
    }
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(x).join("kino");
    }
    if let Some(h) = std::env::var_os("HOME") {
        return PathBuf::from(h).join(".config/kino");
    }
    PathBuf::from(".kino")
}

pub fn cache_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(a) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(a).join("Kino/cache");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join("Library/Caches/Kino");
        }
    }
    if let Some(x) = std::env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(x).join("kino");
    }
    if let Some(h) = std::env::var_os("HOME") {
        return PathBuf::from(h).join(".cache/kino");
    }
    PathBuf::from(".kino-cache")
}

pub fn device_name() -> String {
    if let Ok(n) = std::env::var("COMPUTERNAME") {
        return n;
    }
    if let Ok(n) = std::fs::read_to_string("/etc/hostname") {
        let n = n.trim();
        if !n.is_empty() {
            return n.to_string();
        }
    }
    if let Ok(n) = std::env::var("HOSTNAME") {
        return n;
    }
    "Desktop".into()
}

fn random_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for i in 0..2 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        h.write_u32(std::process::id());
        h.write_u8(i);
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

impl Config {
    fn path() -> PathBuf {
        config_dir().join("config.json")
    }

    pub fn load() -> Self {
        let mut c: Config = std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if c.device_id.is_empty() {
            c.device_id = random_id();
            c.save();
        }
        c
    }

    pub fn save(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(b) = serde_json::to_vec_pretty(self) {
            let tmp = dir.join("config.json.tmp");
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(&tmp, Self::path());
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(Self::path(), std::fs::Permissions::from_mode(0o600));
            }
        }
    }

    pub fn server(&self) -> Option<&SavedServer> {
        let id = self.active_server.as_ref()?;
        self.servers.iter().find(|s| &s.id == id)
    }

    pub fn server_mut(&mut self) -> Option<&mut SavedServer> {
        let id = self.active_server.clone()?;
        self.servers.iter_mut().find(|s| s.id == id)
    }

    pub fn upsert_server(&mut self, s: SavedServer) {
        if let Some(e) = self.servers.iter_mut().find(|e| e.id == s.id) {
            e.name = s.name;
            e.url = s.url;
            e.version = s.version;
        } else {
            self.servers.push(s.clone());
        }
        self.active_server = Some(s.id);
    }
}
