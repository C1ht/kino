//! Jellyfin DTOs (only the fields Kino reads). Field names follow the server's
//! PascalCase JSON; everything is optional so newer/older servers deserialize.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const TICKS_PER_SEC: f64 = 10_000_000.0;

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct PublicSystemInfo {
    pub server_name: Option<String>,
    pub version: Option<String>,
    pub id: Option<String>,
    pub local_address: Option<String>,
    pub startup_wizard_completed: Option<bool>,
}

#[derive(Deserialize, Serialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct UserDto {
    pub id: String,
    pub name: String,
    pub server_id: Option<String>,
    pub primary_image_tag: Option<String>,
    pub has_password: bool,
    pub has_configured_password: bool,
    pub policy: Option<UserPolicy>,
}

#[derive(Deserialize, Serialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct UserPolicy {
    pub is_administrator: bool,
    pub enable_content_deletion: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct AuthResult {
    pub user: Option<UserDto>,
    pub access_token: Option<String>,
    pub server_id: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct QuickConnectResult {
    pub authenticated: bool,
    pub secret: String,
    pub code: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct ItemsResult {
    pub items: Vec<Item>,
    pub total_record_count: i64,
    pub start_index: i64,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct UserData {
    pub played_percentage: Option<f64>,
    pub unplayed_item_count: Option<i64>,
    pub playback_position_ticks: i64,
    pub play_count: i64,
    pub is_favorite: bool,
    pub played: bool,
    pub last_played_date: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Person {
    pub name: String,
    pub id: String,
    pub role: Option<String>,
    #[serde(rename = "Type")]
    pub kind: Option<String>,
    pub primary_image_tag: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct NameId {
    pub name: String,
    pub id: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Chapter {
    pub start_position_ticks: i64,
    pub name: Option<String>,
    pub image_tag: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaStream {
    pub codec: Option<String>,
    pub language: Option<String>,
    pub title: Option<String>,
    pub display_title: Option<String>,
    pub profile: Option<String>,
    #[serde(rename = "Type")]
    pub kind: Option<String>,
    pub index: i64,
    pub is_default: bool,
    pub is_forced: bool,
    pub is_external: bool,
    pub is_hearing_impaired: bool,
    pub is_text_subtitle_stream: bool,
    pub delivery_method: Option<String>,
    pub delivery_url: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub bit_rate: Option<i64>,
    pub bit_depth: Option<i64>,
    pub channels: Option<i64>,
    pub channel_layout: Option<String>,
    pub sample_rate: Option<i64>,
    pub average_frame_rate: Option<f64>,
    pub real_frame_rate: Option<f64>,
    pub video_range: Option<String>,
    pub video_range_type: Option<String>,
    pub video_do_vi_title: Option<String>,
    pub is_interlaced: bool,
}

impl MediaStream {
    pub fn is(&self, t: &str) -> bool {
        self.kind.as_deref() == Some(t)
    }
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaSource {
    pub id: String,
    pub path: Option<String>,
    pub container: Option<String>,
    pub size: Option<i64>,
    pub name: Option<String>,
    pub bitrate: Option<i64>,
    pub run_time_ticks: Option<i64>,
    pub supports_direct_play: bool,
    pub supports_direct_stream: bool,
    pub supports_transcoding: bool,
    pub transcoding_url: Option<String>,
    pub media_streams: Vec<MediaStream>,
    pub default_audio_stream_index: Option<i64>,
    pub default_subtitle_stream_index: Option<i64>,
    pub is_remote: bool,
    pub protocol: Option<String>,
}

impl MediaSource {
    pub fn video(&self) -> Option<&MediaStream> {
        self.media_streams.iter().find(|s| s.is("Video"))
    }
    pub fn audio(&self) -> impl Iterator<Item = &MediaStream> {
        self.media_streams.iter().filter(|s| s.is("Audio"))
    }
    pub fn subs(&self) -> impl Iterator<Item = &MediaStream> {
        self.media_streams.iter().filter(|s| s.is("Subtitle"))
    }
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct TrickplayInfo {
    pub width: i64,
    pub height: i64,
    pub tile_width: i64,
    pub tile_height: i64,
    pub thumbnail_count: i64,
    pub interval: i64,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct RemoteTrailer {
    pub url: Option<String>,
    pub name: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub original_title: Option<String>,
    pub server_id: Option<String>,
    #[serde(rename = "Type")]
    pub kind: String,
    pub collection_type: Option<String>,
    pub media_type: Option<String>,
    pub is_folder: bool,
    pub overview: Option<String>,
    pub taglines: Vec<String>,
    pub production_year: Option<i64>,
    pub premiere_date: Option<String>,
    pub end_date: Option<String>,
    pub date_created: Option<String>,
    pub official_rating: Option<String>,
    pub community_rating: Option<f64>,
    pub run_time_ticks: Option<i64>,
    pub genres: Vec<String>,
    pub genre_items: Vec<NameId>,
    pub studios: Vec<NameId>,
    pub people: Vec<Person>,
    pub production_locations: Vec<String>,
    pub image_tags: HashMap<String, String>,
    pub backdrop_image_tags: Vec<String>,
    pub parent_backdrop_item_id: Option<String>,
    pub parent_backdrop_image_tags: Vec<String>,
    pub parent_thumb_item_id: Option<String>,
    pub parent_thumb_image_tag: Option<String>,
    pub series_primary_image_tag: Option<String>,
    pub primary_image_aspect_ratio: Option<f64>,
    pub user_data: Option<UserData>,
    pub series_id: Option<String>,
    pub series_name: Option<String>,
    pub season_id: Option<String>,
    pub season_name: Option<String>,
    pub index_number: Option<i64>,
    pub parent_index_number: Option<i64>,
    pub parent_id: Option<String>,
    pub child_count: Option<i64>,
    pub recursive_item_count: Option<i64>,
    pub media_sources: Vec<MediaSource>,
    pub media_streams: Vec<MediaStream>,
    pub chapters: Vec<Chapter>,
    pub trickplay: Option<HashMap<String, HashMap<String, TrickplayInfo>>>,
    pub remote_trailers: Vec<RemoteTrailer>,
    pub local_trailer_count: Option<i64>,
    pub can_delete: Option<bool>,
    pub status: Option<String>,
    pub is_hd: Option<bool>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub movie_count: Option<i64>,
    pub series_count: Option<i64>,
    pub episode_count: Option<i64>,
}

impl Item {
    pub fn is_series(&self) -> bool {
        self.kind == "Series"
    }
    pub fn is_episode(&self) -> bool {
        self.kind == "Episode"
    }
    pub fn is_movie(&self) -> bool {
        self.kind == "Movie"
    }
    pub fn is_person(&self) -> bool {
        self.kind == "Person"
    }
    pub fn is_collection(&self) -> bool {
        self.kind == "BoxSet"
    }
    pub fn played(&self) -> bool {
        self.user_data.as_ref().is_some_and(|u| u.played)
    }
    pub fn favorite(&self) -> bool {
        self.user_data.as_ref().is_some_and(|u| u.is_favorite)
    }
    pub fn position_ticks(&self) -> i64 {
        self.user_data.as_ref().map(|u| u.playback_position_ticks).unwrap_or(0)
    }
    pub fn unplayed_count(&self) -> Option<i64> {
        self.user_data.as_ref().and_then(|u| u.unplayed_item_count).filter(|n| *n > 0)
    }
    /// Fraction watched (0..1) for in-progress items.
    pub fn progress(&self) -> Option<f32> {
        let rt = self.run_time_ticks? as f64;
        let pos = self.position_ticks() as f64;
        if pos > 0.0 && rt > 0.0 { Some((pos / rt).clamp(0.0, 1.0) as f32) } else { None }
    }
    pub fn runtime_secs(&self) -> Option<f64> {
        self.run_time_ticks.map(|t| t as f64 / TICKS_PER_SEC)
    }
    pub fn remaining_secs(&self) -> Option<f64> {
        let rt = self.run_time_ticks? as f64;
        Some(((rt - self.position_ticks() as f64) / TICKS_PER_SEC).max(0.0))
    }
    pub fn primary_tag(&self) -> Option<&str> {
        self.image_tags.get("Primary").map(|s| s.as_str())
    }
    pub fn year_range(&self) -> Option<String> {
        let y = self.production_year?;
        if self.is_series() {
            let end = self.end_date.as_deref().and_then(|d| d.get(..4)).and_then(|s| s.parse::<i64>().ok());
            return Some(match (end, self.status.as_deref()) {
                (_, Some("Continuing")) => format!("{y} to now"),
                (Some(e), _) if e != y => format!("{y} to {e}"),
                _ => y.to_string(),
            });
        }
        Some(y.to_string())
    }
    /// "S2, E4"
    pub fn episode_code(&self) -> Option<String> {
        Some(format!("S{}, E{}", self.parent_index_number?, self.index_number?))
    }
    pub fn first_genre(&self) -> Option<&str> {
        self.genres.first().map(|s| s.as_str())
    }
    pub fn people_of(&self, kind: &str) -> Vec<&Person> {
        self.people.iter().filter(|p| p.kind.as_deref() == Some(kind)).collect()
    }
    pub fn source(&self) -> Option<&MediaSource> {
        self.media_sources.first()
    }
    pub fn streams(&self) -> &[MediaStream] {
        match self.media_sources.first() {
            Some(s) if !s.media_streams.is_empty() => &s.media_streams,
            _ => &self.media_streams,
        }
    }
    /// Badges like 4K / HD, HDR / DV, 5.1, CC derived from the streams.
    pub fn quality_badges(&self) -> Vec<String> {
        let mut out = Vec::new();
        let streams = self.streams();
        if let Some(v) = streams.iter().find(|s| s.is("Video")) {
            let w = v.width.unwrap_or(0);
            let h = v.height.unwrap_or(0);
            if w >= 3200 || h >= 2000 {
                out.push("4K".into());
            } else if w >= 1200 || h >= 700 {
                out.push("HD".into());
            }
            match v.video_range_type.as_deref().unwrap_or("") {
                t if t.starts_with("DOVI") => out.push("Dolby Vision".into()),
                t if t.starts_with("HDR10") || t == "HLG" => out.push("HDR".into()),
                _ => {
                    if v.video_range.as_deref() == Some("HDR") {
                        out.push("HDR".into())
                    }
                }
            }
        } else if self.is_hd == Some(true) {
            out.push("HD".into());
        }
        if let Some(a) = streams.iter().filter(|s| s.is("Audio")).max_by_key(|s| s.channels.unwrap_or(0)) {
            match a.channels.unwrap_or(0) {
                8 => out.push("7.1".into()),
                6 => out.push("5.1".into()),
                _ => {}
            }
        }
        if streams.iter().any(|s| s.is("Subtitle")) {
            out.push("CC".into());
        }
        out
    }
    pub fn trickplay_for(&self, source_id: &str) -> Option<(i64, TrickplayInfo)> {
        let tp = self.trickplay.as_ref()?;
        let m = tp.get(source_id).or_else(|| tp.values().next())?;
        // Prefer the smallest width ≥ 200 for the scrub preview.
        let mut v: Vec<_> = m.iter().filter_map(|(k, i)| Some((k.parse::<i64>().ok()?, i.clone()))).collect();
        v.sort_by_key(|(w, _)| *w);
        v.iter().find(|(w, _)| *w >= 200).cloned().or_else(|| v.last().cloned())
    }
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct PlaybackInfoResponse {
    pub media_sources: Vec<MediaSource>,
    pub play_session_id: Option<String>,
    pub error_code: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaSegment {
    #[serde(rename = "Type")]
    pub kind: String,
    pub start_ticks: i64,
    pub end_ticks: i64,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct SegmentsResult {
    pub items: Vec<MediaSegment>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct QueryFilters {
    pub genres: Vec<NameId>,
    pub tags: Vec<String>,
}

/// Server found by UDP discovery.
#[derive(Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct DiscoveredServer {
    pub address: String,
    pub id: String,
    pub name: String,
}

// ---- formatting helpers ------------------------------------------------------

/// "2 h 14 min" / "48 min"
pub fn fmt_runtime(secs: f64) -> String {
    let m = (secs / 60.0).round() as i64;
    if m >= 60 { format!("{} h {} min", m / 60, m % 60) } else { format!("{m} min") }
}

/// Like fmt_runtime but keeps a two-digit minute (list view "2 h 08 min").
pub fn fmt_runtime_list(secs: f64) -> String {
    let m = (secs / 60.0).round() as i64;
    if m >= 60 { format!("{} h {:02} min", m / 60, m % 60) } else { format!("{m} min") }
}

/// "1:26:04" / "4:05"
pub fn fmt_clock(secs: f64) -> String {
    let s = secs.max(0.0).round() as i64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

pub fn fmt_size(bytes: i64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.0} MB", b / 1e6)
    } else {
        format!("{:.0} KB", b / 1e3)
    }
}

pub fn fmt_bitrate(bps: i64) -> String {
    let b = bps as f64;
    if b >= 1e6 { format!("{:.1} Mbps", b / 1e6) } else { format!("{:.0} kbps", b / 1e3) }
}

/// Days since an ISO-8601 date, rendered like the design ("3 days ago", "Last month").
pub fn fmt_ago(iso: &str) -> String {
    let Some(days) = days_since(iso) else { return String::new() };
    match days {
        d if d < 1 => "Today".into(),
        1 => "Yesterday".into(),
        d if d < 7 => format!("{d} days ago"),
        d if d < 14 => "Last week".into(),
        d if d < 31 => format!("{} weeks ago", d / 7),
        d if d < 62 => "Last month".into(),
        d if d < 365 => format!("{} months ago", d / 30),
        d if d < 730 => "Last year".into(),
        d => format!("{} years ago", d / 365),
    }
}

pub fn days_since(iso: &str) -> Option<i64> {
    let (y, m, d) = (iso.get(0..4)?.parse::<i64>().ok()?, iso.get(5..7)?.parse::<i64>().ok()?, iso.get(8..10)?.parse::<i64>().ok()?);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64 / 86400;
    Some(now - days_from_civil(y, m, d))
}

/// Howard Hinnant's days_from_civil.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn lang_name(code: &str) -> String {
    let n = match code.to_ascii_lowercase().as_str() {
        "eng" | "en" => "English",
        "spa" | "es" => "Spanish",
        "fre" | "fra" | "fr" => "French",
        "ger" | "deu" | "de" => "German",
        "ita" | "it" => "Italian",
        "jpn" | "ja" => "Japanese",
        "kor" | "ko" => "Korean",
        "chi" | "zho" | "zh" => "Chinese",
        "por" | "pt" => "Portuguese",
        "rus" | "ru" => "Russian",
        "dan" | "da" => "Danish",
        "swe" | "sv" => "Swedish",
        "nor" | "nob" | "no" => "Norwegian",
        "fin" | "fi" => "Finnish",
        "dut" | "nld" | "nl" => "Dutch",
        "pol" | "pl" => "Polish",
        "tur" | "tr" => "Turkish",
        "ara" | "ar" => "Arabic",
        "hin" | "hi" => "Hindi",
        "heb" | "he" => "Hebrew",
        "gre" | "ell" | "el" => "Greek",
        "cze" | "ces" | "cs" => "Czech",
        "hun" | "hu" => "Hungarian",
        "tha" | "th" => "Thai",
        "ukr" | "uk" => "Ukrainian",
        "und" | "" => "Unknown",
        other => return other.to_string(),
    };
    n.to_string()
}

/// "DTS-HD MA 5.1", "AC3 5.1", "AAC stereo"
pub fn audio_desc(s: &MediaStream) -> String {
    let codec = match s.codec.as_deref().unwrap_or("").to_ascii_lowercase().as_str() {
        "dts" => match s.profile.as_deref() {
            Some(p) if p.contains("MA") => "DTS-HD MA".to_string(),
            Some(p) if p.contains("HRA") || p.contains("HD") => "DTS-HD".to_string(),
            Some(p) if p.contains("X") => "DTS:X".to_string(),
            _ => "DTS".to_string(),
        },
        "truehd" => "TrueHD".into(),
        "eac3" => "E-AC3".into(),
        "ac3" => "AC3".into(),
        "aac" => "AAC".into(),
        "flac" => "FLAC".into(),
        "opus" => "Opus".into(),
        "mp3" => "MP3".into(),
        "vorbis" => "Vorbis".into(),
        c if c.starts_with("pcm") => "PCM".into(),
        c => c.to_ascii_uppercase(),
    };
    let ch = match s.channels.unwrap_or(0) {
        1 => "mono".to_string(),
        2 => "stereo".to_string(),
        6 => "5.1".to_string(),
        8 => "7.1".to_string(),
        0 => String::new(),
        n => format!("{n} ch"),
    };
    format!("{codec} {ch}").trim().to_string()
}

pub fn sub_format(s: &MediaStream) -> String {
    match s.codec.as_deref().unwrap_or("").to_ascii_lowercase().as_str() {
        "subrip" | "srt" => "SRT".into(),
        "ass" => "ASS".into(),
        "ssa" => "SSA".into(),
        "pgssub" | "pgs" => "PGS".into(),
        "dvdsub" | "vobsub" => "VobSub".into(),
        "webvtt" | "vtt" => "WebVTT".into(),
        "mov_text" => "TX3G".into(),
        "dvbsub" => "DVB".into(),
        c => c.to_ascii_uppercase(),
    }
}

/// "Spanish, forced" / "English, SDH" / "English, commentary"
pub fn track_label(s: &MediaStream) -> String {
    let mut name = s.language.as_deref().map(lang_name).unwrap_or_else(|| "Unknown".into());
    if let Some(t) = &s.title {
        let tl = t.to_ascii_lowercase();
        if tl.contains("comment") {
            name.push_str(", commentary");
        } else if tl.contains("sdh") {
            name.push_str(", SDH");
        }
    }
    if s.is_hearing_impaired && !name.contains("SDH") {
        name.push_str(", SDH");
    }
    if s.is_forced {
        name.push_str(", forced");
    }
    name
}

pub fn video_codec_desc(s: &MediaStream) -> String {
    let c = match s.codec.as_deref().unwrap_or("").to_ascii_lowercase().as_str() {
        "hevc" | "h265" => "HEVC".to_string(),
        "h264" | "avc" => "H.264".to_string(),
        "av1" => "AV1".to_string(),
        "vp9" => "VP9".to_string(),
        "vp8" => "VP8".to_string(),
        "mpeg2video" => "MPEG-2".to_string(),
        "mpeg4" => "MPEG-4".to_string(),
        "vc1" => "VC-1".to_string(),
        c => c.to_ascii_uppercase(),
    };
    match &s.profile {
        Some(p) if !p.is_empty() => format!("{c}, {p}"),
        _ => c,
    }
}

pub fn container_desc(c: &str) -> String {
    match c.split(',').next().unwrap_or(c) {
        "mkv" | "matroska" => "Matroska (MKV)".into(),
        "mp4" | "mov" => "MPEG-4 (MP4)".into(),
        "avi" => "AVI".into(),
        "ts" | "mpegts" => "MPEG-TS".into(),
        "m2ts" => "Blu-ray (M2TS)".into(),
        "webm" => "WebM".into(),
        other => other.to_ascii_uppercase(),
    }
}
