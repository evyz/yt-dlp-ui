use crate::{models::*, process::*};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::Sender,
};
pub const ALLOW: &str = "Нужна конвертация";
fn encoders(hw: &str) -> Vec<&'static str> {
    let mut list = vec![];
    for (label, encoder) in [
        ("NVIDIA", "h264_nvenc"),
        ("Intel", "h264_qsv"),
        ("AMD", "h264_amf"),
    ] {
        if hw == "Авто" || hw == label {
            list.push(encoder)
        }
    }
    list.push("libx264");
    list
}
// Hardware encoders default to a low fixed bitrate (2 Mbps for NVENC), so always ask for
// constant quality. The values aim at visually close copies for further editing.
pub fn quality(encoder: &str) -> &'static [&'static str] {
    match encoder {
        "h264_nvenc" => &["-rc", "vbr", "-cq", "19", "-b:v", "0"],
        "h264_qsv" => &["-global_quality", "19"],
        "h264_amf" => &["-rc", "cqp", "-qp_i", "19", "-qp_p", "21"],
        "libx264" => &["-crf", "18"],
        "libx265" => &["-crf", "20"],
        "libvpx-vp9" => &["-crf", "24", "-b:v", "0"],
        "libsvtav1" => &["-crf", "24"],
        _ => &[],
    }
}
pub fn finish(
    o: &Options,
    tools: &[PathBuf; 3],
    input: &Path,
    output: &Path,
    stop: &Stop,
    tx: &Sender<Event>,
) -> Result<(), String> {
    let mut raw = String::new();
    run(
        command(&tools[2])
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type,codec_name,width,height:format=duration",
                "-of",
                "json",
            ])
            .arg(input),
        stop,
        |s| raw.push_str(s),
    )?;
    let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let stream = |kind: &str| {
        v["streams"]
            .as_array()?
            .iter()
            .find(|s| s["codec_type"] == kind)
    };
    let video = stream("video");
    let audio = stream("audio");
    if audio.is_none() && o.audio {
        return Err("Нет аудиопотока".into());
    }
    let audio_codec = audio.and_then(|s| s["codec_name"].as_str()).unwrap_or("");
    let duration = v["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|d| *d > 0.);
    let format = o.format();
    let mut vc = "copy";
    let mut scale = None;
    if !o.audio {
        let video = video.ok_or("Нет видеопотока")?;
        let source = video["codec_name"].as_str().unwrap_or("");
        let target = if o.preset() {
            "h264"
        } else {
            match o.codec.as_str() {
                "H.264" => "h264",
                "H.265" => "hevc",
                "VP9" => "vp9",
                "AV1" => "av1",
                _ if format == "WebM" && !matches!(source, "vp8" | "vp9" | "av1") => "vp9",
                _ => source,
            }
        };
        let cap = if o.preset() { 1080 } else { o.height as u64 };
        if cap > 0
            && let (Some(w), Some(h)) = (video["width"].as_u64(), video["height"].as_u64())
            && w.min(h) > cap
        {
            scale = Some(if w < h {
                format!("scale={cap}:-2")
            } else {
                format!("scale=-2:{cap}")
            });
        }
        if source != target || scale.is_some() {
            vc = match target {
                "hevc" => "libx265",
                "vp9" => "libvpx-vp9",
                "av1" => "libsvtav1",
                _ => "libx264",
            }
        }
    }
    let ac = match format {
        _ if audio.is_none() => "copy",
        "MP3" => "libmp3lame",
        "M4A" => "aac",
        "WAV" => "pcm_s16le",
        "MP4" if audio_codec != "aac" => "aac",
        "WebM" if audio_codec != "opus" => "libopus",
        _ => "copy",
    };
    let converting = vc != "copy" || ac != "copy";
    if converting && o.preset() && !o.convert {
        return Err(ALLOW.into());
    }
    let mut error = String::new();
    for encoder in if vc == "libx264" {
        encoders(&o.hw)
    } else {
        vec![vc]
    } {
        if encoder.starts_with("h264_")
            && run(
                command(&tools[1])
                    .args([
                        "-v",
                        "error",
                        "-f",
                        "lavfi",
                        "-i",
                        "color=size=320x240",
                        "-frames:v",
                        "1",
                        "-c:v",
                        encoder,
                    ])
                    .args(quality(encoder))
                    .args(["-f", "null", "-"]),
                stop,
                |_| {},
            )
            .is_err()
        {
            continue;
        }
        let stage = if converting {
            format!("Конвертация · {}", if o.audio { ac } else { encoder })
        } else {
            "Упаковка без перекодирования".into()
        };
        let _ = tx.send(Event::Stage(stage.clone(), None));
        let mut c = command(&tools[1]);
        c.args(["-y", "-v", "error", "-nostats", "-progress", "pipe:1", "-i"])
            .arg(input);
        if o.audio {
            c.arg("-vn");
        } else {
            c.args(["-map", "0:v:0", "-c:v", encoder])
                .args(quality(encoder));
            if encoder != "copy" {
                c.args(["-pix_fmt", "yuv420p"]);
            }
        }
        if let Some(filter) = &scale {
            c.args(["-vf", filter]);
        }
        c.args(["-map", "0:a:0?", "-c:a", ac]);
        if ac != "copy" && ac != "pcm_s16le" {
            c.args(["-b:a", &format!("{}k", if o.audio { o.rate } else { 192 })]);
        }
        match run(c.arg(output), stop, |s| {
            if let (Some(t), Some(d)) = (
                s.strip_prefix("out_time_us=")
                    .and_then(|t| t.parse::<f32>().ok()),
                duration,
            ) {
                let _ = tx.send(Event::Stage(
                    stage.clone(),
                    Some((t / 1e6 / d).clamp(0., 1.)),
                ));
            }
        }) {
            Ok(_) => return Ok(()),
            Err(e) => error = e,
        }
    }
    Err(error)
}
