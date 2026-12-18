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
        Source::parse(&self.url)?;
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

#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    Youtube,
    Instagram(String),
}
impl Source {
    pub fn parse(link: &str) -> Result<Self, String> {
        let bad = "Вставьте ссылку на YouTube или Instagram Reels, /p/ или /tv/";
        let u = url::Url::parse(link.trim()).map_err(|_| bad)?;
        if !matches!(u.scheme(), "http" | "https")
            || !u.username().is_empty()
            || u.password().is_some()
            || u.port().is_some()
        {
            return Err(bad.into());
        }
        let host = u.host_str().ok_or(bad)?;
        if matches!(
            host,
            "youtu.be" | "youtube.com" | "www.youtube-nocookie.com"
        ) || host.ends_with(".youtube.com")
        {
            return Ok(Self::Youtube);
        }
        if !matches!(
            host,
            "instagram.com"
                | "www.instagram.com"
                | "m.instagram.com"
                | "instagr.am"
                | "www.instagr.am"
        ) {
            return Err(bad.into());
        }
        let parts = u.path().trim_matches('/').split('/').collect::<Vec<_>>();
        let (kind, id) = match parts.as_slice() {
            [k, id] | [_, k, id] => (*k, *id),
            _ => return Err(bad.into()),
        };
        let kind = match kind {
            "reels" | "reel" => "reel",
            "p" | "tv" => kind,
            _ => return Err(bad.into()),
        };
        if id.is_empty()
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(bad.into());
        }
        Ok(Self::Instagram(format!(
            "https://www.instagram.com/{kind}/{id}/"
        )))
    }
    pub fn normalized(link: &str) -> String {
        match Self::parse(link) {
            Ok(Self::Instagram(url)) => url,
            _ => link.trim().into(),
        }
    }
}
#[test]
fn source_links() {
    assert_eq!(
        Source::normalized("https://instagram.com/person/reels/AB_-9/?igsh=x"),
        "https://www.instagram.com/reel/AB_-9/"
    );
    for link in [
        "https://www.instagram.com/p/abc/",
        "https://instagram.com/tv/123",
        "https://instagram.com/reel/xyz",
    ] {
        assert!(matches!(Source::parse(link), Ok(Source::Instagram(_))))
    }
    for link in [
        "https://instagram.com/profile/",
        "https://instagram.com.evil.org/p/id",
        "https://instagram.com@evil.org/p/id",
        "file:///p/id",
        "https://instagram.com/reel/",
    ] {
        assert!(Source::parse(link).is_err())
    }
    assert_eq!(Source::parse("https://youtu.be/abc"), Ok(Source::Youtube));
}
