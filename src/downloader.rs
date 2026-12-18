use crate::{ffmpeg, metadata, models::*, process::*};
use std::{path::PathBuf, sync::mpsc::Sender};
// Codec names differ by site: YouTube reports avc1/mp4a, TikTok reports h264/aac.
const PREMIERE: &str = "bv[vcodec~='^(avc|h264)']+ba[acodec~='^(mp4a|aac)']/b[vcodec~='^(avc|h264)'][acodec~='^(mp4a|aac)'][format_id!^=download]";
// Rank formats instead of filtering them. In yt-dlp "res" is the short edge, so 1080 also
// covers 1080x1920, and a native stream in the requested codec wins at equal resolution.
// "lang" stays first to keep the original audio track on dubbed videos.
fn sorting(o: &Options) -> String {
    let h = if o.preset() { 1080 } else { o.height };
    let mut s = String::from("lang,res");
    if h > 0 {
        s += &format!(":{h}");
    }
    let codec = if o.preset() { "H.264" } else { &o.codec };
    s += match codec {
        "H.264" => ",vcodec:h264",
        "H.265" => ",vcodec:h265",
        "VP9" => ",vcodec:vp9",
        "AV1" => ",vcodec:av01",
        _ => "",
    };
    s += match o.format() {
        "MP4" => ",acodec:aac",
        "WebM" => ",acodec:opus",
        _ => "",
    };
    s
}
fn args(o: &Options) -> Vec<String> {
    let selector = if o.audio {
        "ba/b".into()
    } else if o.preset() && !o.convert {
        if matches!(Source::parse(&o.url), Ok(Source::Youtube)) {
            PREMIERE.into()
        } else {
            // Instagram and TikTok can return a single MP4 without codec hints.
            // Take it anyway, then verify the actual streams with FFprobe.
            format!("{PREMIERE}/b/bv+ba/bv")
        }
    } else {
        "bv+ba/b/bv".into()
    };
    let mut a = vec![
        "-f".into(),
        selector,
        "-N".into(),
        o.segments.to_string(),
        "--merge-output-format".into(),
        if o.preset() && !o.convert {
            "mp4".into()
        } else {
            "mkv".into()
        },
    ];
    if !o.audio {
        a.extend(["-S".into(), sorting(o)]);
    }
    let suffix = if o.clip {
        a.extend([
            "--download-sections".into(),
            format!("*{}-{}", o.start, o.end),
        ]);
        if o.accurate {
            a.push("--force-keyframes-at-cuts".into());
        }
        format!(" [{}-{}]", o.start, o.end).replace(':', "-")
    } else {
        String::new()
    };
    a.extend([
        "--windows-filenames".into(),
        "-o".into(),
        format!("%(title).85s [%(id)s]{suffix}.%(ext)s"),
        "--newline".into(),
        "--progress".into(),
        "--no-simulate".into(),
        "--progress-template".into(),
        "download:DL|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s"
            .into(),
        "--progress-template".into(),
        "postprocess:PP|%(progress.postprocessor)s".into(),
        "--print".into(),
        "after_move:FILE|%(filepath)s".into(),
        "--".into(),
        o.url.clone(),
    ]);
    a
}
fn progress(s: &str) -> Option<Event> {
    if s.starts_with("PP|") || s.starts_with("[Merger]") {
        return Some(Event::Stage("Объединение и обработка".into(), None));
    }
    let mut p = s.strip_prefix("DL|")?.split('|').map(str::trim);
    let value = p
        .next()?
        .trim_end_matches('%')
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| (v / 100.).clamp(0., 1.));
    Some(Event::Stage(
        format!("Загрузка · {} · осталось {}", p.next()?, p.next()?),
        value,
    ))
}
fn local_clip(
    o: &Options,
    ff: &std::path::Path,
    file: &std::path::Path,
    stop: &Stop,
) -> Result<PathBuf, String> {
    let duration = crate::timecode::range(&o.start, &o.end, None)?;
    let name = format!(
        "{} [{}-{}].mkv",
        file.file_stem().unwrap_or_default().to_string_lossy(),
        o.start.replace(':', "-"),
        o.end.replace(':', "-")
    );
    let dest = file.with_file_name(name);
    let mut c = command(ff);
    c.args(["-v", "error", "-ss", &o.start, "-i"])
        .arg(file)
        .args(["-t", &duration.to_string()]);
    if o.accurate {
        if o.audio {
            c.args(["-vn", "-c:a", "flac"]);
        } else {
            c.args(["-c:v", "libx264"])
                .args(ffmpeg::quality("libx264"))
                .args(["-c:a", "aac", "-b:a", "192k"]);
        }
    } else {
        c.args(["-c", "copy"]);
    }
    run(c.arg(&dest), stop, |_| {})?;
    Ok(dest)
}
pub fn download(
    o: &Options,
    tools: &[PathBuf; 3],
    tx: &Sender<Event>,
    stop: &Stop,
) -> Result<PathBuf, String> {
    let meta = metadata::get(&tools[0], &o.url, stop, false)?;
    let _ = tx.send(Event::Title(meta.title));
    o.validate(meta.duration)?;
    std::fs::create_dir_all(&o.folder).map_err(|e| e.to_string())?;
    let tmp = tempfile::tempdir_in(&o.folder).map_err(|e| e.to_string())?;
    let _ = tx.send(Event::Stage("Загрузка".into(), None));
    let fetch = |opts: &Options| -> Result<PathBuf, String> {
        let mut input = None;
        run(
            metadata::yt(&tools[0])
                .current_dir(tmp.path())
                .arg("--ffmpeg-location")
                .arg(&tools[1])
                .args(args(opts)),
            stop,
            |s| {
                if let Some(f) = s.strip_prefix("FILE|") {
                    input = Some(tmp.path().join(f))
                }
                if let Some(e) = progress(s) {
                    let _ = tx.send(e);
                }
            },
        )
        .map_err(|e| {
            if o.preset() && !o.convert && e.contains("Requested format is not available") {
                ffmpeg::ALLOW.into()
            } else {
                e
            }
        })?;
        input.ok_or_else(|| "yt-dlp не сообщил путь к файлу".into())
    };
    let input = match fetch(o) {
        Err(e) if o.clip && e.contains("cannot be partially downloaded") => {
            let _ = tx.send(Event::Stage(
                "Источник требует полной загрузки".into(),
                None,
            ));
            let file = fetch(&Options {
                clip: false,
                ..o.clone()
            })?;
            let _ = tx.send(Event::Stage("Нарезка FFmpeg".into(), None));
            local_clip(o, &tools[1], &file, stop)?
        }
        other => other?,
    };
    let ext = o.format().to_lowercase();
    let output = tmp.path().join(format!("result.{ext}"));
    ffmpeg::finish(o, tools, &input, &output, stop, tx)?;
    let stem = input
        .file_stem()
        .ok_or("Нет имени файла")?
        .to_string_lossy();
    for n in 0..10000 {
        let suffix = if n == 0 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let dest = o.folder.join(format!("{stem}{suffix}.{ext}"));
        if dest.exists() {
            continue;
        }
        #[cfg(windows)]
        let result = std::fs::rename(&output, &dest);
        #[cfg(not(windows))]
        let result = std::fs::hard_link(&output, &dest);
        match result {
            Ok(()) => return Ok(dest),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Слишком много копий".into())
}
#[test]
fn selection() {
    let mut o = Options {
        url: "https://www.youtube.com/shorts/abc".into(),
        ..Default::default()
    };
    assert_eq!(args(&o)[1], PREMIERE);
    assert_eq!(sorting(&o), "lang,res:1080,vcodec:h264,acodec:aac");
    o.clip = true;
    let a = args(&o);
    assert!(a.contains(&"*00:00:00-00:01:00".into()));
    assert!(!a.contains(&"--force-keyframes-at-cuts".into()));
    o.accurate = true;
    assert!(args(&o).contains(&"--force-keyframes-at-cuts".into()));
}
#[test]
fn prefers_native_codec() {
    let mut o = Options {
        url: "https://youtu.be/abc".into(),
        premiere: false,
        height: 720,
        codec: "H.264".into(),
        ..Default::default()
    };
    assert_eq!(args(&o)[1], "bv+ba/b/bv");
    assert_eq!(sorting(&o), "lang,res:720,vcodec:h264,acodec:aac");
    o.height = 0;
    o.video = "WebM".into();
    o.codec = "VP9".into();
    assert_eq!(sorting(&o), "lang,res,vcodec:vp9,acodec:opus");
    o.video = "MKV".into();
    o.codec = "Авто".into();
    assert_eq!(sorting(&o), "lang,res");
    o.audio = true;
    assert!(!args(&o).contains(&"-S".into()));
}
#[test]
fn events() {
    assert!(matches!(
        progress("DL| 50.0%|2MB/s|01:20"),
        Some(Event::Stage(_, Some(0.5)))
    ));
    assert!(matches!(
        progress("DL|NA|NA|NA"),
        Some(Event::Stage(_, None))
    ));
    assert!(progress("DL|oops").is_none());
}
#[test]
#[ignore = "requires portable tools"]
fn portable_media() {
    let dir = std::env::current_dir()
        .unwrap()
        .join("dist/MediaDownloader");
    let tools = ["yt-dlp.exe", "ffmpeg.exe", "ffprobe.exe"].map(|n| dir.join(n));
    let stop = Stop::default();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("fixture.mp4");
    run(
        command(&tools[1])
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x240:rate=24",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440",
                "-t",
                "3",
                "-c:v",
                "libx264",
                "-c:a",
                "aac",
            ])
            .arg(&src),
        &stop,
        |_| {},
    )
    .unwrap();
    let mut o = Options {
        url: url::Url::from_file_path(&src).unwrap().into(),
        premiere: false,
        height: 0,
        ..Default::default()
    };
    let folder = tmp.path().join("Тест папка");
    std::fs::create_dir(&folder).unwrap();
    let mut path = None;
    let mut seen = false;
    run(
        metadata::yt(&tools[0])
            .current_dir(&folder)
            .arg("--enable-file-urls")
            .arg("--ffmpeg-location")
            .arg(&tools[1])
            .args(args(&o)),
        &stop,
        |s| {
            println!("{s}");
            seen |= matches!(progress(s), Some(Event::Stage(_, Some(_))));
            if let Some(p) = s.strip_prefix("FILE|") {
                path = Some(folder.join(p))
            }
        },
    )
    .unwrap();
    let file = path.unwrap();
    assert!(file.is_file());
    assert!(seen);
    let (tx, _rx) = std::sync::mpsc::channel();
    o.premiere = true;
    for fmt in ["MP4", "MP3", "M4A", "WAV", "WebM", "MKV"] {
        o.audio = matches!(fmt, "MP3" | "M4A" | "WAV");
        o.premiere = fmt == "MP4";
        o.music = fmt.into();
        o.video = fmt.into();
        let output = folder.join(format!("export.{fmt}"));
        ffmpeg::finish(&o, &tools, &file, &output, &stop, &tx).unwrap();
        let mut codecs = Vec::new();
        run(
            command(&tools[2])
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=codec_name",
                    "-of",
                    "csv=p=0",
                ])
                .arg(output),
            &stop,
            |s| codecs.push(s.to_string()),
        )
        .unwrap();
        let expected = match fmt {
            "MP3" => vec!["mp3"],
            "WAV" => vec!["pcm_s16le"],
            "M4A" => vec!["aac"],
            "WebM" => vec!["vp9", "opus"],
            _ => vec!["h264", "aac"],
        };
        assert_eq!(codecs, expected);
    }
    o.clip = true;
    o.start = "00:00:01".into();
    o.end = "00:00:02".into();
    o.accurate = true;
    let clip = local_clip(&o, &tools[1], &file, &stop).unwrap();
    assert!(clip.to_string_lossy().contains("00-00-01-00-00-02"));
    let duration = run(
        command(&tools[2])
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration",
                "-of",
                "csv=p=0",
            ])
            .arg(clip),
        &stop,
        |_| {},
    )
    .unwrap()
    .parse::<f32>()
    .unwrap();
    assert!((duration - 1.).abs() < 0.2, "unexpected length {duration}");
}

#[test]
fn instagram_formats() {
    let mut o = Options {
        url: "https://www.instagram.com/reel/Abc/".into(),
        ..Default::default()
    };
    assert_eq!(args(&o)[1], format!("{PREMIERE}/b/bv+ba/bv"));
    assert!(args(&o).iter().any(|v| v.starts_with("lang,res:1080,")));
    o.audio = true;
    assert_eq!(args(&o)[1], "ba/b");
}
#[test]
#[ignore = "requires portable tools"]
fn portable_media_instagram() {
    let dir = std::env::current_dir()
        .unwrap()
        .join("dist/MediaDownloader");
    let tools = ["yt-dlp.exe", "ffmpeg.exe", "ffprobe.exe"].map(|n| dir.join(n));
    let stop = Stop::default();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("portrait.mp4");
    run(
        command(&tools[1])
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=540x960:rate=10",
                "-t",
                "1",
                "-c:v",
                "libx264",
            ])
            .arg(&src),
        &stop,
        |_| {},
    )
    .unwrap();
    let o = Options {
        url: "https://www.instagram.com/reel/Example/".into(),
        premiere: false,
        height: 360,
        hw: "CPU".into(),
        ..Default::default()
    };
    let mut a = args(&o);
    a.truncate(a.len() - 2);
    let mut path = None;
    run(
        metadata::yt(&tools[0])
            .current_dir(tmp.path())
            .arg("--enable-file-urls")
            .arg("--ffmpeg-location")
            .arg(&tools[1])
            .args(a)
            .arg("--")
            .arg(url::Url::from_file_path(&src).unwrap().as_str()),
        &stop,
        |s| {
            if let Some(p) = s.strip_prefix("FILE|") {
                path = Some(tmp.path().join(p))
            }
        },
    )
    .unwrap();
    let (tx, _rx) = std::sync::mpsc::channel();
    let output = tmp.path().join("out.mp4");
    ffmpeg::finish(&o, &tools, &path.unwrap(), &output, &stop, &tx).unwrap();
    let dims = run(
        command(&tools[2])
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=width,height",
                "-of",
                "csv=p=0",
            ])
            .arg(output),
        &stop,
        |_| {},
    )
    .unwrap();
    assert_eq!(dims, "360,640");
}
