//! Blocking Jellyfin HTTP client (called from worker threads, never the UI thread).
//! Endpoints and parameters checked against the server's OpenAPI spec (10.9+ /
//! 12.x layout: /UserItems/Resume, /UserPlayedItems, /Items?userId=…).

#![allow(dead_code)]

use super::models::*;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::time::Duration;

pub const CLIENT_NAME: &str = "Kino";
pub const CLIENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Fields requested for cards and lists.
pub const CARD_FIELDS: &str = "PrimaryImageAspectRatio,Genres,DateCreated,MediaSourceCount,Overview";
/// Fields for a detail page.
pub const DETAIL_FIELDS: &str =
    "Overview,Genres,People,Studios,Taglines,MediaSources,MediaStreams,Chapters,Trickplay,RemoteTrailers,LocalTrailerCount,DateCreated,ProductionLocations,CanDelete,ChildCount,RecursiveItemCount,EndDate";

#[derive(Clone)]
pub struct Client {
    pub base: String,
    pub device_id: String,
    pub device_name: String,
    pub token: Option<String>,
    pub user_id: Option<String>,
    agent: ureq::Agent,
}

#[derive(Debug, Clone)]
pub enum ApiError {
    /// Could not reach the server at all.
    Network(String),
    /// HTTP status error (401 = bad credentials / expired token).
    Status(u16),
    /// Reachable but the response was not what we expected.
    Parse(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Network(e) => write!(f, "Network error: {e}"),
            ApiError::Status(401) => write!(f, "Wrong username or password."),
            ApiError::Status(c) => write!(f, "The server answered with error {c}."),
            ApiError::Parse(e) => write!(f, "Unexpected response: {e}"),
        }
    }
}

impl From<ureq::Error> for ApiError {
    fn from(e: ureq::Error) -> Self {
        match e {
            ureq::Error::StatusCode(c) => ApiError::Status(c),
            other => ApiError::Network(other.to_string()),
        }
    }
}

pub type R<T> = Result<T, ApiError>;

pub fn make_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(6)))
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent(format!("{CLIENT_NAME}/{CLIENT_VERSION}"))
        .build()
        .into()
}

/// Normalise what a person types into a base URL: add scheme, strip trailing
/// slash and a trailing "/web" (people paste the web UI address).
pub fn normalize_url(input: &str) -> String {
    let mut s = input.trim().trim_end_matches('/').to_string();
    if !s.contains("://") {
        s = format!("http://{s}");
    }
    for suffix in ["/web/index.html", "/web/#", "/web"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.to_string();
        }
    }
    s.trim_end_matches('/').to_string()
}

impl Client {
    pub fn new(base: &str, device_id: &str, device_name: &str) -> Self {
        Client {
            base: normalize_url(base),
            device_id: device_id.to_string(),
            device_name: device_name.to_string(),
            token: None,
            user_id: None,
            agent: make_agent(),
        }
    }

    pub fn with_auth(mut self, token: &str, user_id: &str) -> Self {
        self.token = Some(token.to_string());
        self.user_id = Some(user_id.to_string());
        self
    }

    pub fn uid(&self) -> &str {
        self.user_id.as_deref().unwrap_or("")
    }

    pub fn auth_header(&self) -> String {
        let esc = |s: &str| s.replace('"', "'");
        let mut h = format!(
            "MediaBrowser Client=\"{}\", Device=\"{}\", DeviceId=\"{}\", Version=\"{}\"",
            CLIENT_NAME,
            esc(&self.device_name),
            esc(&self.device_id),
            CLIENT_VERSION
        );
        if let Some(t) = &self.token {
            h.push_str(&format!(", Token=\"{t}\""));
        }
        h
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    pub fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> R<T> {
        let mut req = self.agent.get(self.url(path)).header("Authorization", self.auth_header()).header("Accept", "application/json");
        for (k, v) in query {
            if !v.is_empty() {
                req = req.query(*k, v);
            }
        }
        let mut resp = req.call()?;
        resp.body_mut().with_config().limit(64 * 1024 * 1024).read_json::<T>().map_err(|e| ApiError::Parse(e.to_string()))
    }

    fn post_json<T: DeserializeOwned>(&self, path: &str, query: &[(&str, String)], body: &Value) -> R<T> {
        let mut req = self.agent.post(self.url(path)).header("Authorization", self.auth_header()).header("Accept", "application/json");
        for (k, v) in query {
            if !v.is_empty() {
                req = req.query(*k, v);
            }
        }
        let mut resp = req.send_json(body)?;
        resp.body_mut().with_config().limit(64 * 1024 * 1024).read_json::<T>().map_err(|e| ApiError::Parse(e.to_string()))
    }

    /// POST/DELETE where we don't care about the response body.
    fn send(&self, method: &str, path: &str, query: &[(&str, String)], body: Option<&Value>) -> R<()> {
        let url = self.url(path);
        let mut q = String::new();
        for (k, v) in query {
            if !v.is_empty() {
                q.push(if q.is_empty() { '?' } else { '&' });
                q.push_str(k);
                q.push('=');
                q.push_str(&urlencode(v));
            }
        }
        let full = format!("{url}{q}");
        let auth = self.auth_header();
        match method {
            "DELETE" => {
                self.agent.delete(&full).header("Authorization", &auth).call()?;
            }
            _ => {
                let req = self.agent.post(&full).header("Authorization", &auth);
                match body {
                    Some(b) => req.send_json(b)?,
                    None => req.send_empty()?,
                };
            }
        }
        Ok(())
    }

    // ---- server & auth ---------------------------------------------------------

    pub fn public_info(&self) -> R<PublicSystemInfo> {
        let info: PublicSystemInfo = self.get("/System/Info/Public", &[])?;
        if info.id.is_none() && info.server_name.is_none() {
            return Err(ApiError::Parse("not a Jellyfin server".into()));
        }
        Ok(info)
    }

    pub fn public_users(&self) -> R<Vec<UserDto>> {
        self.get("/Users/Public", &[])
    }

    pub fn authenticate(&self, username: &str, password: &str) -> R<AuthResult> {
        self.post_json("/Users/AuthenticateByName", &[], &json!({ "Username": username, "Pw": password }))
    }

    pub fn quick_connect_enabled(&self) -> R<bool> {
        self.get("/QuickConnect/Enabled", &[])
    }

    pub fn quick_connect_initiate(&self) -> R<QuickConnectResult> {
        self.post_json("/QuickConnect/Initiate", &[], &json!({}))
    }

    pub fn quick_connect_state(&self, secret: &str) -> R<QuickConnectResult> {
        self.get("/QuickConnect/Connect", &[("secret", secret.to_string())])
    }

    pub fn quick_connect_auth(&self, secret: &str) -> R<AuthResult> {
        self.post_json("/Users/AuthenticateWithQuickConnect", &[], &json!({ "Secret": secret }))
    }

    pub fn me(&self) -> R<UserDto> {
        self.get("/Users/Me", &[])
    }

    pub fn logout(&self) -> R<()> {
        self.send("POST", "/Sessions/Logout", &[], None)
    }

    // ---- browsing ----------------------------------------------------------------

    pub fn views(&self) -> R<ItemsResult> {
        self.get("/UserViews", &[("userId", self.uid().into())])
    }

    pub fn resume(&self, limit: u32) -> R<ItemsResult> {
        self.get(
            "/UserItems/Resume",
            &[
                ("userId", self.uid().into()),
                ("limit", limit.to_string()),
                ("fields", CARD_FIELDS.into()),
                ("mediaTypes", "Video".into()),
                ("enableImageTypes", "Primary,Backdrop,Thumb".into()),
                ("imageTypeLimit", "1".into()),
                ("enableUserData", "true".into()),
            ],
        )
    }

    pub fn next_up(&self, limit: u32, series_id: Option<&str>) -> R<ItemsResult> {
        self.get(
            "/Shows/NextUp",
            &[
                ("userId", self.uid().into()),
                ("limit", limit.to_string()),
                ("fields", CARD_FIELDS.into()),
                ("seriesId", series_id.unwrap_or("").into()),
                // Per-series "next up" should land on a half-watched episode; the home
                // shelf merges resume items separately, so exclude them there.
                ("enableResumable", if series_id.is_some() { "true" } else { "false" }.into()),
                ("enableUserData", "true".into()),
                ("imageTypeLimit", "1".into()),
            ],
        )
    }

    pub fn latest(&self, parent: &str, types: &str, limit: u32) -> R<Vec<Item>> {
        self.get(
            "/Items/Latest",
            &[
                ("userId", self.uid().into()),
                ("parentId", parent.into()),
                ("includeItemTypes", types.into()),
                ("limit", limit.to_string()),
                ("fields", CARD_FIELDS.into()),
                ("enableUserData", "true".into()),
                ("imageTypeLimit", "1".into()),
                ("groupItems", "true".into()),
            ],
        )
    }

    /// Generic /Items query. `extra` carries filters, sort, paging.
    pub fn items(&self, extra: &[(&str, String)]) -> R<ItemsResult> {
        let mut q: Vec<(&str, String)> = vec![
            ("userId", self.uid().into()),
            ("enableUserData", "true".into()),
            ("imageTypeLimit", "1".into()),
            ("enableTotalRecordCount", "true".into()),
        ];
        if !extra.iter().any(|(k, _)| *k == "fields") {
            q.push(("fields", CARD_FIELDS.into()));
        }
        q.extend(extra.iter().cloned());
        self.get("/Items", &q)
    }

    pub fn item(&self, id: &str) -> R<Item> {
        // /Items/{id} returns everything for a single item (fields are implied).
        self.get(&format!("/Items/{id}"), &[("userId", self.uid().into())])
    }

    pub fn seasons(&self, series_id: &str) -> R<ItemsResult> {
        self.get(
            &format!("/Shows/{series_id}/Seasons"),
            &[("userId", self.uid().into()), ("enableUserData", "true".into()), ("fields", "Overview".into())],
        )
    }

    pub fn episodes(&self, series_id: &str, season_id: &str) -> R<ItemsResult> {
        self.get(
            &format!("/Shows/{series_id}/Episodes"),
            &[
                ("userId", self.uid().into()),
                ("seasonId", season_id.into()),
                ("fields", "Overview,PrimaryImageAspectRatio,MediaSources".into()),
                ("enableUserData", "true".into()),
            ],
        )
    }

    pub fn all_episodes(&self, series_id: &str) -> R<ItemsResult> {
        self.get(
            &format!("/Shows/{series_id}/Episodes"),
            &[("userId", self.uid().into()), ("fields", "Overview".into()), ("enableUserData", "true".into())],
        )
    }

    pub fn similar(&self, id: &str, limit: u32) -> R<ItemsResult> {
        self.get(
            &format!("/Items/{id}/Similar"),
            &[("userId", self.uid().into()), ("limit", limit.to_string()), ("fields", CARD_FIELDS.into())],
        )
    }

    pub fn filters(&self, parent: &str, types: &str) -> R<QueryFilters> {
        self.get(
            "/Items/Filters2",
            &[("userId", self.uid().into()), ("parentId", parent.into()), ("includeItemTypes", types.into()), ("recursive", "true".into())],
        )
    }

    pub fn persons_search(&self, term: &str, limit: u32) -> R<ItemsResult> {
        self.get(
            "/Persons",
            &[("userId", self.uid().into()), ("searchTerm", term.into()), ("limit", limit.to_string()), ("enableImages", "true".into())],
        )
    }

    pub fn collections(&self) -> R<ItemsResult> {
        self.items(&[
            ("includeItemTypes", "BoxSet".into()),
            ("recursive", "true".into()),
            ("sortBy", "SortName".into()),
            ("fields", "ChildCount,RecursiveItemCount,PrimaryImageAspectRatio".into()),
        ])
    }

    pub fn create_collection(&self, name: &str, ids: &[String]) -> R<()> {
        self.send("POST", "/Collections", &[("name", name.into()), ("ids", ids.join(","))], None)
    }

    pub fn add_to_collection(&self, collection: &str, ids: &[String]) -> R<()> {
        self.send("POST", &format!("/Collections/{collection}/Items"), &[("ids", ids.join(","))], None)
    }

    // ---- user state ----------------------------------------------------------------

    pub fn set_played(&self, id: &str, played: bool) -> R<()> {
        let path = format!("/UserPlayedItems/{id}");
        self.send(if played { "POST" } else { "DELETE" }, &path, &[("userId", self.uid().into())], None)
    }

    pub fn set_favorite(&self, id: &str, fav: bool) -> R<()> {
        let path = format!("/UserFavoriteItems/{id}");
        self.send(if fav { "POST" } else { "DELETE" }, &path, &[("userId", self.uid().into())], None)
    }

    pub fn delete_item(&self, id: &str) -> R<()> {
        self.send("DELETE", &format!("/Items/{id}"), &[], None)
    }

    // ---- playback ----------------------------------------------------------------

    /// A device profile that declares direct play for every container and codec:
    /// libmpv (FFmpeg) decodes anything the server can hold, so the server never
    /// needs to convert. Subtitles are embedded or fetched as external files and
    /// rendered by libass/mpv.
    pub fn device_profile(max_bitrate: i64) -> Value {
        let ext = ["srt", "subrip", "ass", "ssa", "vtt", "webvtt", "sub", "smi", "ttml"];
        let embed = ["srt", "subrip", "ass", "ssa", "vtt", "webvtt", "pgs", "pgssub", "dvdsub", "dvbsub", "sub", "mov_text", "ttml"];
        let mut subs: Vec<Value> = embed.iter().map(|f| json!({ "Format": f, "Method": "Embed" })).collect();
        subs.extend(ext.iter().map(|f| json!({ "Format": f, "Method": "External" })));
        json!({
            "Name": "Kino (libmpv)",
            "MaxStreamingBitrate": max_bitrate,
            "MaxStaticBitrate": max_bitrate,
            "MusicStreamingTranscodingBitrate": 384000,
            "DirectPlayProfiles": [
                { "Type": "Video" },
                { "Type": "Audio" }
            ],
            "TranscodingProfiles": [
                { "Container": "ts", "Type": "Video", "VideoCodec": "h264,hevc", "AudioCodec": "aac,ac3,eac3,opus", "Protocol": "hls", "Context": "Streaming", "MaxAudioChannels": "8", "MinSegments": 1, "BreakOnNonKeyFrames": true },
                { "Container": "mp3", "Type": "Audio", "AudioCodec": "mp3", "Protocol": "http", "Context": "Streaming" }
            ],
            "ContainerProfiles": [],
            "CodecProfiles": [],
            "SubtitleProfiles": subs,
        })
    }

    pub fn playback_info(
        &self,
        id: &str,
        media_source_id: Option<&str>,
        audio_index: Option<i64>,
        sub_index: Option<i64>,
        max_bitrate: i64,
        start_ticks: i64,
        allow_direct: bool,
    ) -> R<PlaybackInfoResponse> {
        let mut body = json!({
            "UserId": self.uid(),
            "MaxStreamingBitrate": max_bitrate,
            "StartTimeTicks": start_ticks,
            "DeviceProfile": Self::device_profile(max_bitrate),
            // Off only for "Play converted": forces the server to hand back a transcoding URL.
            "EnableDirectPlay": allow_direct,
            "EnableDirectStream": allow_direct,
            "EnableTranscoding": true,
            "AllowVideoStreamCopy": true,
            "AllowAudioStreamCopy": true,
            "AutoOpenLiveStream": true,
        });
        if let Some(m) = media_source_id {
            body["MediaSourceId"] = json!(m);
        }
        if let Some(a) = audio_index {
            body["AudioStreamIndex"] = json!(a);
        }
        if let Some(s) = sub_index {
            body["SubtitleStreamIndex"] = json!(s);
        }
        self.post_json(&format!("/Items/{id}/PlaybackInfo"), &[("userId", self.uid().into())], &body)
    }

    /// Static (direct play) stream URL. Auth travels in mpv's HTTP header, not the URL.
    pub fn direct_stream_url(&self, item_id: &str, source: &MediaSource, play_session: &str) -> String {
        let container = source.container.as_deref().unwrap_or("").split(',').next().unwrap_or("");
        let ext = if container.is_empty() { String::new() } else { format!(".{container}") };
        format!(
            "{}/Videos/{}/stream{}?static=true&mediaSourceId={}&deviceId={}&playSessionId={}",
            self.base,
            item_id,
            ext,
            urlencode(&source.id),
            urlencode(&self.device_id),
            urlencode(play_session)
        )
    }

    pub fn absolute(&self, path_or_url: &str) -> String {
        if path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
            path_or_url.to_string()
        } else {
            format!("{}{}", self.base, path_or_url)
        }
    }

    pub fn report_start(&self, body: &Value) -> R<()> {
        self.send("POST", "/Sessions/Playing", &[], Some(body))
    }
    pub fn report_progress(&self, body: &Value) -> R<()> {
        self.send("POST", "/Sessions/Playing/Progress", &[], Some(body))
    }
    pub fn report_stopped(&self, body: &Value) -> R<()> {
        self.send("POST", "/Sessions/Playing/Stopped", &[], Some(body))
    }

    pub fn segments(&self, id: &str) -> R<SegmentsResult> {
        self.get(&format!("/MediaSegments/{id}"), &[])
    }

    // ---- images --------------------------------------------------------------------

    /// /Items/{id}/Images/{type}?tag=…&maxWidth=…&quality=90
    pub fn image_url(&self, id: &str, kind: &str, tag: Option<&str>, max_w: u32) -> String {
        let mut u = format!("{}/Items/{}/Images/{}?maxWidth={}&quality=90", self.base, id, kind, max_w);
        if let Some(t) = tag {
            u.push_str("&tag=");
            u.push_str(&urlencode(t));
        }
        u
    }

    pub fn user_image_url(&self, user_id: &str, tag: &str) -> String {
        format!("{}/UserImage?userId={}&tag={}&maxWidth=256", self.base, user_id, urlencode(tag))
    }

    pub fn trickplay_url(&self, id: &str, width: i64, index: i64, source_id: &str) -> String {
        format!("{}/Videos/{}/Trickplay/{}/{}.jpg?mediaSourceId={}", self.base, id, width, index, urlencode(source_id))
    }

    /// Fetch raw bytes (images) with auth.
    pub fn fetch_bytes(&self, url: &str) -> R<Vec<u8>> {
        let mut resp = self.agent.get(url).header("Authorization", self.auth_header()).call()?;
        resp.body_mut().with_config().limit(32 * 1024 * 1024).read_to_vec().map_err(|e| ApiError::Network(e.to_string()))
    }
}

pub fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

// ---- image helpers on items ------------------------------------------------------

impl Client {
    /// Poster (2:3) for an item; episodes fall back to the series poster.
    pub fn poster_url(&self, it: &Item, w: u32) -> Option<String> {
        if let Some(t) = it.primary_tag() {
            if !it.is_episode() {
                return Some(self.image_url(&it.id, "Primary", Some(t), w));
            }
        }
        if let (Some(sid), Some(t)) = (&it.series_id, &it.series_primary_image_tag) {
            return Some(self.image_url(sid, "Primary", Some(t), w));
        }
        it.primary_tag().map(|t| self.image_url(&it.id, "Primary", Some(t), w))
    }

    /// Landscape (16:9) still: episode primary, else thumb, else backdrop.
    pub fn landscape_url(&self, it: &Item, w: u32) -> Option<String> {
        if it.is_episode() {
            if let Some(t) = it.primary_tag() {
                return Some(self.image_url(&it.id, "Primary", Some(t), w));
            }
        }
        if let Some(t) = it.image_tags.get("Thumb") {
            return Some(self.image_url(&it.id, "Thumb", Some(t), w));
        }
        if let (Some(id), Some(t)) = (&it.parent_thumb_item_id, &it.parent_thumb_image_tag) {
            return Some(self.image_url(id, "Thumb", Some(t), w));
        }
        // Last resort: the poster, cropped by the card (better than placeholder art).
        self.backdrop_url(it, w).or_else(|| it.primary_tag().map(|t| self.image_url(&it.id, "Primary", Some(t), w)))
    }

    pub fn backdrop_url(&self, it: &Item, w: u32) -> Option<String> {
        if let Some(t) = it.backdrop_image_tags.first() {
            return Some(self.image_url(&it.id, "Backdrop", Some(t), w));
        }
        if let (Some(id), Some(t)) = (&it.parent_backdrop_item_id, it.parent_backdrop_image_tags.first()) {
            return Some(self.image_url(id, "Backdrop", Some(t), w));
        }
        None
    }

    pub fn person_url(&self, p: &Person, w: u32) -> Option<String> {
        p.primary_image_tag.as_ref().map(|t| self.image_url(&p.id, "Primary", Some(t), w))
    }
}
