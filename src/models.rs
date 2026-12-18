use grab_engine::{Clip, Codec, Encoder, Format};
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
    /// The same settings in the form the engine understands.
    pub fn request(&self) -> grab_engine::Options {
        grab_engine::Options {
            url: self.url.clone(),
            folder: std::path::absolute(&self.folder).unwrap_or_else(|_| self.folder.clone()),
            format: match self.format() {
                _ if self.preset() => Format::Premiere,
                "MKV" => Format::Mkv,
                "WebM" => Format::Webm,
                "MP3" => Format::Mp3,
                "M4A" => Format::M4a,
                "WAV" => Format::Wav,
                _ => Format::Mp4,
            },
            height: self.height,
            codec: match self.codec.as_str() {
                "H.264" => Codec::H264,
                "H.265" => Codec::H265,
                "VP9" => Codec::Vp9,
                "AV1" => Codec::Av1,
                _ => Codec::Auto,
            },
            bitrate: self.rate,
            encoder: match self.hw.as_str() {
                "Авто" => Encoder::Auto,
                "NVIDIA" => Encoder::Nvidia,
                "Intel" => Encoder::Intel,
                "AMD" => Encoder::Amd,
                _ => Encoder::Cpu,
            },
            segments: self.segments,
            clip: self.clip.then(|| Clip {
                start: self.start.clone(),
                end: self.end.clone(),
                accurate: self.accurate,
            }),
            allow_convert: self.convert,
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct Record {
    pub title: String,
    pub info: String,
    pub path: PathBuf,
}

#[test]
fn engine_request() {
    let mut o = Options {
        url: "https://youtu.be/abc".into(),
        ..Default::default()
    };
    let r = o.request();
    assert_eq!((r.format, r.encoder), (Format::Premiere, Encoder::Auto));
    assert!(r.clip.is_none() && !r.allow_convert && r.folder.is_absolute());
    o.premiere = false;
    for (name, format) in [
        ("MP4", Format::Mp4),
        ("MKV", Format::Mkv),
        ("WebM", Format::Webm),
    ] {
        o.video = name.into();
        assert_eq!(o.request().format, format);
    }
    for (name, codec) in [
        ("Авто", Codec::Auto),
        ("H.264", Codec::H264),
        ("H.265", Codec::H265),
        ("VP9", Codec::Vp9),
        ("AV1", Codec::Av1),
    ] {
        o.codec = name.into();
        assert_eq!(o.request().codec, codec);
    }
    for (name, encoder) in [
        ("NVIDIA", Encoder::Nvidia),
        ("Intel", Encoder::Intel),
        ("AMD", Encoder::Amd),
        ("CPU", Encoder::Cpu),
    ] {
        o.hw = name.into();
        assert_eq!(o.request().encoder, encoder);
    }
    (o.height, o.rate, o.segments) = (720, 320, 4);
    (o.clip, o.accurate, o.convert) = (true, true, true);
    let r = o.request();
    assert_eq!((r.height, r.bitrate, r.segments), (720, 320, 4));
    let c = r.clip.unwrap();
    assert_eq!((&*c.start, &*c.end), ("00:00:00", "00:01:00"));
    assert!(c.accurate && r.allow_convert);
    // Audio wins over the Premiere flag.
    (o.audio, o.premiere) = (true, true);
    for (name, format) in [
        ("MP3", Format::Mp3),
        ("M4A", Format::M4a),
        ("WAV", Format::Wav),
    ] {
        o.music = name.into();
        assert_eq!(o.request().format, format);
    }
}
