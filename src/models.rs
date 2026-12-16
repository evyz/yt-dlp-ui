use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub folder: PathBuf,
    pub audio: bool,
    pub premiere: bool,
    pub video: String,
    pub music: String,
    pub height: u32,
    pub rate: u32,
    pub codec: String,
    pub hw: String,
    pub segments: u8,
    pub paths: [PathBuf; 3],
    #[serde(skip)]
    pub url: String,
    #[serde(skip)]
    pub clip: bool,
    #[serde(skip)]
    pub start: String,
    #[serde(skip)]
    pub end: String,
    #[serde(skip)]
    pub accurate: bool,
    #[serde(skip)]
    pub convert: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            folder: dirs::download_dir().unwrap_or_else(|| ".".into()),
            audio: false,
            premiere: true,
            video: "MP4".into(),
            music: "MP3".into(),
            height: 1080,
            rate: 192,
            codec: "Авто".into(),
            hw: "Авто".into(),
            segments: 8,
            paths: Default::default(),
            url: String::new(),
            clip: false,
            start: "00:00:00".into(),
            end: "00:01:00".into(),
            accurate: false,
            convert: false,
        }
    }
}
impl Options {
    pub fn preset(&self) -> bool {
        self.premiere && !self.audio
    }
    pub fn format(&self) -> &str {
        if self.audio {
            &self.music
        } else if self.premiere {
            "MP4"
        } else {
            &self.video
        }
    }
    pub fn quality(&self) -> String {
        if self.audio {
            if self.music == "WAV" {
                "PCM".into()
            } else {
                format!("{} кбит/с", self.rate)
            }
        } else if self.premiere {
            "1080p · H.264 + AAC".into()
        } else {
            format!(
                "{} · {}",
                if self.height == 0 {
                    "Макс.".into()
                } else {
                    format!("{}p", self.height)
                },
                self.codec
            )
        }
    }
    pub fn summary(&self) -> String {
        format!(
            "{} · {}  {}",
            self.format(),
            self.quality(),
            if self.clip {
                format!("{} — {}", self.start, self.end)
            } else {
                String::new()
            }
        )
    }
    pub fn validate(&self, d: Option<f64>) -> Result<(), String> {
        let valid = url::Url::parse(&self.url).is_ok_and(|u| {
            matches!(u.scheme(), "https" | "http")
                && u.host_str().is_some_and(|h| {
                    h == "youtu.be"
                        || h == "youtube.com"
                        || h.ends_with(".youtube.com")
                        || h == "www.youtube-nocookie.com"
                })
        });
        if !valid {
            return Err("Нужна ссылка на YouTube".into());
        }
        if self.clip {
            crate::timecode::range(&self.start, &self.end, d)?;
        }
        if self.format() == "WebM" && matches!(self.codec.as_str(), "H.264" | "H.265") {
            return Err("Для WebM выберите VP9, AV1 или Авто".into());
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
pub struct Record {
    pub title: String,
    pub info: String,
    pub path: PathBuf,
}
pub enum Event {
    Title(String),
    Stage(String, Option<f32>),
    Done(PathBuf),
    Error(String),
    Unavailable,
    Cancelled,
}
