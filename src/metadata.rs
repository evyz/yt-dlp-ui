use crate::process::*;
use serde_json::Value;
use std::{collections::BTreeSet, path::Path, process::Command};
pub struct Meta {
    pub title: String,
    pub details: String,
    pub duration: Option<f64>,
    pub image: Option<eframe::egui::ColorImage>,
}
pub fn yt(path: &Path) -> Command {
    let mut c = command(path);
    c.args([
        "--ignore-config",
        "--no-playlist",
        "--playlist-items",
        "1",
        "--encoding",
        "utf-8",
        "--no-color",
    ]);
    if let Some(d) = crate::dependencies::find("deno", Path::new("")) {
        c.arg("--js-runtimes").arg(format!("deno:{}", d.display()));
    }
    c
}
pub fn get(path: &Path, url: &str, stop: &Stop, preview: bool) -> Result<Meta, String> {
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut c = yt(path);
    c.args(["-j", "--skip-download"]);
    if preview {
        c.args(["--no-simulate", "--write-thumbnail", "-o", "cover.%(ext)s"])
            .current_dir(tmp.path());
    }
    let raw = run(c.args(["--", url]), stop, |_| {})?;
    let v: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let mut heights = BTreeSet::new();
    let mut codecs = BTreeSet::new();
    for f in v["formats"].as_array().into_iter().flatten() {
        if let Some(h) = f["height"].as_u64() {
            heights.insert(h.min(f["width"].as_u64().unwrap_or(h)));
        }
        for k in ["vcodec", "acodec"] {
            if let Some(s) = f[k].as_str().filter(|s| *s != "none") {
                codecs.insert(s.split('.').next().unwrap());
            }
        }
    }
    let duration = v["duration"].as_f64();
    let size = v["filesize"]
        .as_f64()
        .or(v["filesize_approx"].as_f64())
        .map(|s| format!(" · ≈ {:.1} МБ (исходник)", s / 1e6))
        .unwrap_or_default();
    let details = format!(
        "{} · {}{}\n{}   /   {}",
        v["uploader"].as_str().unwrap_or("—"),
        duration
            .map(|d| crate::timecode::show(d as u64))
            .unwrap_or_else(|| "—".into()),
        size,
        heights
            .iter()
            .map(|h| format!("{h}p"))
            .collect::<Vec<_>>()
            .join(" "),
        codecs.into_iter().collect::<Vec<_>>().join(", ")
    );
    let image = std::fs::read_dir(tmp.path()).ok().and_then(|mut files| {
        files.find_map(|f| {
            // TikTok covers do not always match their file extension.
            let i = image::ImageReader::open(f.ok()?.path())
                .ok()?
                .with_guessed_format()
                .ok()?
                .decode()
                .ok()?
                .thumbnail(360, 202)
                .to_rgba8();
            Some(eframe::egui::ColorImage::from_rgba_unmultiplied(
                [i.width() as _, i.height() as _],
                &i,
            ))
        })
    });
    Ok(Meta {
        title: v["title"].as_str().unwrap_or(url).into(),
        duration,
        details,
        image,
    })
}
