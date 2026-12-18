use std::path::PathBuf;
pub const NAMES: [&str; 3] = ["yt-dlp", "ffmpeg", "ffprobe"];
pub fn tools(paths: &[PathBuf; 3]) -> [Option<PathBuf>; 3] {
    std::array::from_fn(|i| grab_engine::find_tool(NAMES[i], &paths[i]))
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
