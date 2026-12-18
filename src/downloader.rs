use crate::{ffmpeg, metadata, models::*, process::*};
use std::{path::PathBuf, sync::mpsc::Sender};
const PREMIERE: &str =
    "bv[vcodec^=avc1][height<=1080]+ba[acodec^=mp4a]/b[vcodec^=avc1][acodec^=mp4a][height<=1080]";
fn args(o: &Options) -> Vec<String> {
    let h = if o.preset() { 1080 } else { o.height };
    let filter = if h == 0 {
        String::new()
    } else {
        format!("[height<={h}]")
    };
    let selector = if o.audio {
        "ba/b".into()
    } else if matches!(Source::parse(&o.url), Ok(Source::Instagram(_))) {
        // Instagram can return a single MP4 without codec or dimension hints.
        // Prefer the requested short edge, then verify the actual streams with FFprobe.
        if o.preset() && !o.convert {
            "bv[vcodec^=avc1]+ba[acodec^=mp4a]/b/bv+ba/bv".into()
        } else {
            "bv+ba/b/bv".into()
        }
    } else if o.preset() && !o.convert {
        PREMIERE.into()
    } else {
        format!("bv{filter}+ba/b{filter}")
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
    if h > 0 && !o.audio && matches!(Source::parse(&o.url), Ok(Source::Instagram(_))) {
        a.extend(["-S".into(), format!("res:{h},vcodec:h264,acodec:aac")]);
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
            c.args(["-c:v", "libx264", "-c:a", "aac"]);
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
    let mut o = Options::default();
    assert_eq!(args(&o)[1], PREMIERE);
    o.clip = true;
    let a = args(&o);
    assert!(a.contains(&"*00:00:00-00:01:00".into()));
    assert!(!a.contains(&"--force-keyframes-at-cuts".into()));
    o.accurate = true;
    assert!(args(&o).contains(&"--force-keyframes-at-cuts".into()));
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
    assert_eq!(args(&o)[1], "bv[vcodec^=avc1]+ba[acodec^=mp4a]/b/bv+ba/bv");
    assert!(args(&o).iter().any(|v| v.starts_with("res:1080,")));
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
