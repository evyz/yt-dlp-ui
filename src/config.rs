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
