use grab_engine::{Error, Info, Stop, timecode};
use std::{io::Cursor, path::Path};
pub struct Meta {
    pub title: String,
    pub details: String,
    pub duration: Option<f64>,
    pub image: Option<eframe::egui::ColorImage>,
}
pub fn get(yt_dlp: &Path, url: &str, stop: &Stop) -> Result<Meta, Error> {
    let info = grab_engine::info(yt_dlp, url, true, stop)?;
    Ok(Meta {
        details: details(&info),
        image: info.cover.as_deref().and_then(decode),
        title: info.title,
        duration: info.duration,
    })
}
fn details(i: &Info) -> String {
    format!(
        "{} · {}{}\n{}   /   {}",
        i.uploader.as_deref().unwrap_or("—"),
        i.duration
            .map(|d| timecode::show(d as u64))
            .unwrap_or_else(|| "—".into()),
        i.size
            .map(|s| format!(" · ≈ {:.1} МБ (исходник)", s / 1e6))
            .unwrap_or_default(),
        i.heights
            .iter()
            .map(|h| format!("{h}p"))
            .collect::<Vec<_>>()
            .join(" "),
        i.codecs.join(", ")
    )
}
// TikTok covers do not always match their file extension, so the format is guessed from the data.
fn decode(data: &[u8]) -> Option<eframe::egui::ColorImage> {
    let i = image::ImageReader::new(Cursor::new(data))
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
}
#[test]
fn preview() {
    let mut i = Info::default();
    assert_eq!(details(&i), "— · —\n   /   ");
    i.uploader = Some("A".into());
    i.duration = Some(65.4);
    i.size = Some(2.5e6);
    i.heights = vec![720, 1080];
    i.codecs = vec!["avc1".into(), "mp4a".into()];
    assert_eq!(
        details(&i),
        "A · 00:01:05 · ≈ 2.5 МБ (исходник)\n720p 1080p   /   avc1, mp4a"
    );
    let mut png = Cursor::new(vec![]);
    image::RgbaImage::new(720, 404)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    assert_eq!(decode(png.get_ref()).unwrap().size, [360, 202]);
    assert!(decode(b"not an image").is_none());
}
