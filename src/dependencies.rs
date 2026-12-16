use std::{env, path::PathBuf};
pub const NAMES: [&str; 3] = ["yt-dlp", "ffmpeg", "ffprobe"];
pub fn find(name: &str, manual: &std::path::Path) -> Option<PathBuf> {
    let file = format!("{name}{}", env::consts::EXE_SUFFIX);
    let mut dirs = vec![];
    if let Ok(p) = env::current_exe() {
        dirs.push(p.parent()?.to_owned())
    }
    dirs.extend(
        env::split_paths(&env::var_os("PATH").unwrap_or_default()).filter(|p| p.is_absolute()),
    );
    if let Some(p) = dirs::data_local_dir() {
        dirs.push(p.join("MediaTools"))
    }
    dirs.into_iter()
        .map(|p| p.join(&file))
        .chain([manual.to_owned()])
        .find(|p| p.is_file())
}
pub fn tools(paths: &[PathBuf; 3]) -> [Option<PathBuf>; 3] {
    std::array::from_fn(|i| find(NAMES[i], &paths[i]))
}
pub fn open(p: &std::path::Path) {
    std::process::Command::new(if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    })
    .arg(p)
    .spawn()
    .ok()
    .map(|mut child| std::thread::spawn(move || child.wait()));
}
