use crate::models::*;
use serde::{Deserialize, Serialize};
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub options: Options,
    pub english: bool,
    pub presets: Vec<crate::presets::Preset>,
    pub history: Vec<Record>,
}
fn path() -> std::path::PathBuf {
    dirs::config_local_dir()
        .unwrap_or_default()
        .join("MediaDownloader/settings.json")
}
impl Config {
    pub fn load() -> Self {
        std::fs::read(path())
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> {
        let p = path();
        std::fs::create_dir_all(p.parent().unwrap())?;
        let mut f = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
        serde_json::to_writer_pretty(&mut f, self)?;
        f.persist(p)?;
        Ok(())
    }
}
#[test]
fn reads_settings_of_older_versions() {
    let c: Config = serde_json::from_str(
        r#"{
            "options": {
                "folder": "D:\\Videos", "audio": false, "premiere": false,
                "video": "MKV", "music": "WAV", "height": 720, "rate": 320,
                "codec": "H.265", "hw": "CPU", "segments": 4,
                "paths": ["C:\\yt-dlp.exe", "", ""]
            },
            "english": true,
            "presets": [
                {"name": "A", "format": {"Video": {"container": "MP4", "height": 0, "codec": "AV1"}}}
            ],
            "history": [{"title": "T", "info": "MP4", "path": "D:\\a.mp4"}]
        }"#,
    )
    .unwrap();
    assert!(c.english && c.presets.len() == 1 && c.history.len() == 1);
    assert_eq!(c.options.paths[0].to_str(), Some("C:\\yt-dlp.exe"));
    let r = c.options.request();
    assert_eq!(r.format, grab_engine::Format::Mkv);
    assert_eq!(r.codec, grab_engine::Codec::H265);
    assert_eq!((r.height, r.segments), (720, 4));
}
