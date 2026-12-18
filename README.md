# Media Downloader for Windows x64

Download YouTube videos, public Instagram video posts and public TikTok videos, audio tracks, or selected clips using a native Rust desktop app. Only download content you own or have permission to download.

**For a first install, choose `MediaDownloader-Windows-x64.zip`.** It includes the app and all four tools. You do not need administrator rights, Python, Node.js, Rust, or a separate FFmpeg installation. The Windows build is unsigned. Use **RU / EN** in the header to switch languages. The app remembers your choice. This guide shows both labels.

## Option 1 — Run the portable ZIP

1. Download **MediaDownloader-Windows-x64.zip** from the project's release assets, or use the ZIP supplied with your build. The **Source code** ZIP contains the project files only.
2. Right-click the ZIP in File Explorer and select **Extract All**. Choose a folder you can write to.
3. Open the extracted folder and double-click **MediaDownloader.exe**. Keep the other EXE files beside it. To create a desktop shortcut, right-click the app and select **Send to → Desktop (create shortcut)**.

You can also use PowerShell. Open the folder containing the downloaded ZIP in File Explorer, type `powershell` in the address bar, and press Enter. Run these commands for a fresh installation.

```powershell
$zip = '.\MediaDownloader-Windows-x64.zip'
Get-FileHash -LiteralPath $zip -Algorithm SHA256
```

If the release includes `SHA256SUMS.txt`, compare the printed hash with the ZIP entry. Stop if they differ. The following commands extract the archive under your Windows user profile and start the app.

```powershell
$install = Join-Path $env:LOCALAPPDATA 'MediaDownloaderPortable'
Expand-Archive -LiteralPath $zip -DestinationPath $install
$app = Get-ChildItem -LiteralPath $install -Recurse -Filter MediaDownloader.exe -File | Select-Object -First 1
if (!$app) { throw 'MediaDownloader.exe was not found. Check the ZIP you downloaded.' }
Start-Process -FilePath $app.FullName
```

If the app opens without missing-tool warnings, skip to [Download your first video](#download-your-first-video).

## Option 2 — Set up the standalone EXE

Create a folder such as `%LOCALAPPDATA%\MediaDownloaderPortable` and place **MediaDownloader.exe** there. If you already have the tools, check their locations in [Verify your setup](#verify-your-setup).

### Download the tools manually

Open each release page below and choose the Windows x64 asset under **Assets**. Extract both ZIP files before copying the executables.

| Tool | Download | File to place next to MediaDownloader.exe | Purpose |
| --- | --- | --- | --- |
| [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/latest) | `yt-dlp.exe` | `yt-dlp.exe` | Reads metadata and downloads media |
| [FFmpeg and FFprobe](https://github.com/BtbN/FFmpeg-Builds/releases/latest) | `ffmpeg-master-latest-win64-gpl.zip` | Both `ffmpeg.exe` and `ffprobe.exe` from the extracted `bin` folder | Merges streams, cuts clips, converts files, and checks codecs |
| [Deno](https://github.com/denoland/deno/releases/latest) | `deno-x86_64-pc-windows-msvc.zip` | `deno.exe` | Helps yt-dlp handle YouTube JavaScript challenges |

Deno is recommended for YouTube. The app checks for the other three tools at startup. Keep FFmpeg and FFprobe from the same build together.

```text
MediaDownloaderPortable\
    MediaDownloader.exe
    yt-dlp.exe
    ffmpeg.exe
    ffprobe.exe
    deno.exe
```

### Download the tools with PowerShell instead

If you have the project source and a prebuilt EXE, the included script downloads all four tools and checks their SHA-256 hashes against GitHub release metadata. This method requires PowerShell 7 (`pwsh`), `curl.exe`, and internet access. It does not compile the app.

Open PowerShell in the project root, where `Cargo.toml` is located. Adjust the first line if your EXE is elsewhere. Close the app before replacing files.

```powershell
$exe = Join-Path $HOME 'Downloads\MediaDownloader.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Set $exe to the downloaded EXE path.' }
Get-Command pwsh, curl.exe -ErrorAction Stop
pwsh -NoProfile -File .\scripts\package.ps1 -ToolsOnly
if ($LASTEXITCODE -ne 0) { throw 'Tool setup failed. Check the script output.' }
Copy-Item -LiteralPath $exe -Destination .\dist\MediaDownloader\MediaDownloader.exe
Start-Process -FilePath .\dist\MediaDownloader\MediaDownloader.exe
```

The complete app folder is now `dist\MediaDownloader`. You can move that folder as a unit.

## Verify your setup

Open PowerShell **in the folder containing MediaDownloader.exe**. Run the following commands to check the bundled tools.

```powershell
.\yt-dlp.exe --version
.\ffmpeg.exe -version | Select-Object -First 1
.\ffprobe.exe -version | Select-Object -First 1
.\deno.exe --version
```

Each command should print version information. If you installed the tools elsewhere, check which executables Windows can find on `PATH`.

```powershell
Get-Command yt-dlp.exe, ffmpeg.exe, ffprobe.exe, deno.exe -All | Select-Object Name, Source
```

The app searches for each executable in this order.

1. The directory containing MediaDownloader.exe.
2. Directories on `PATH`.
3. `%LOCALAPPDATA%\MediaTools`.
4. The individual file path saved in **Настройки** (Settings) for yt-dlp, FFmpeg, or FFprobe.

An earlier match takes priority. For a missing tool, click its name in **Настройки**, select the actual EXE, and click **Сохранить** (Save). Deno has no file picker. Put it beside the app or in another automatically searched location. Restart the app after changing `PATH` or copying files.

## Supported links

Paste a link from any supported platform into the same field. Format, audio, clip and destination controls work for all of them.

- **YouTube** supports regular video links, Shorts and youtu.be links.
- **Instagram** supports public Reels and video posts with direct links containing `/reel/`, `/reels/`, `/p/` or `/tv/`. For a carousel, only the first extracted entry is processed. Open a shared redirect in your browser and copy the direct post URL. Stories, profiles, photo-only posts and private videos are outside the scope of this version.
- **TikTok** supports public videos with `tiktok.com/@user/video/…` links and the short `vm.tiktok.com`, `vt.tiktok.com` and `tiktok.com/t/…` links from the Share button. Photo posts, profiles and private videos are not supported. TikTok often offers its highest resolution only in H.265. The **Premiere Pro** preset takes the best H.264 stream without re-encoding. For the highest resolution in H.264, choose **Видео** (Video), MP4, H.264 and 1080p, which may convert the file.

For portrait video on every platform, 1080p refers to the short edge (1080 × 1920). If the selected size is unavailable, scaling down may require conversion. Silent videos have no audio track to extract. Instagram and TikTok may require sign-in or limit access even for public posts. The app does not import cookies or sign in to an account.

## Download your first video

1. Copy a YouTube, public Instagram or public TikTok video URL and click **Вставить** (Paste). Click **Сведения** (Details) to check the title, thumbnail, duration, available resolutions, codecs, and estimated source size when available.
2. Leave **Premiere Pro** selected for MP4 with H.264 video and AAC audio up to 1080p. Compatible streams are copied without re-encoding. If none are available, choose **Разрешить FFmpeg** (Allow conversion) or **Выбрать 720p** (Switch to 720p) and start the download again if needed.
3. To choose a different format, select **Видео** (Video) for MP4, MKV, or WebM, or **Аудио** (Audio) for MP3, M4A, or WAV. WAV uses PCM. When the source offers the selected codec at the chosen resolution, the app takes it directly. Otherwise manual codec selection triggers conversion at near-source quality, so converted files can be larger than the original. H.264 encoding supports NVIDIA NVENC, Intel Quick Sync, and AMD AMF with a software fallback.
4. For a clip, enable **Скачать фрагмент** (Download fragment). Enter a start and end in `HH:MM:SS`. For example, `00:05:20` to `00:06:45` produces a 1 minute 25 second selection. **Быстро** (Fast) may shift the cut to a keyframe. **Точно** (Accurate) takes longer and re-encodes. If the source explicitly rejects partial downloads, the app may download the full video temporarily and cut it locally.
5. Click **Папка…** (Folder) to choose the destination. The default is your Windows Downloads folder. Click **Скачать** (Download). Each click starts a separate job. Progress can restart when the next stream begins.

Closing the app cancels active jobs. Settings and the last 100 completed jobs are stored in `%LOCALAPPDATA%\MediaDownloader\settings.json`.

## Download presets

Use **Presets / Пресеты** below the format controls to switch settings with one click. **Premiere Pro** is the built-in default. Change any format control to leave Premiere mode and customize the settings.

- Click **+ New**, enter a name, choose video or audio, and adjust the format, resolution and codec or audio bitrate. **Save and apply** selects it immediately.
- Click **Edit** next to a saved preset to rename it, change its settings or delete it. Deletion requires a second click.
- The built-in Premiere Pro preset stays available. Select it and click **+ New** to start a custom preset with MP4, H.264 and 1080p. Custom presets use normal conversion rules.
- Presets are saved locally. Switching presets keeps the current URL, clip range and output folder.

## Troubleshooting and updates

| Symptom | What to check |
| --- | --- |
| Settings opens with **Не найдено** (Not found) | Extract the entire ZIP. Check that the EXEs are beside the app, including FFprobe. |
| YouTube extraction fails | Verify Deno, then update yt-dlp. Some videos require sign-in or are region-restricted. The app has no built-in sign-in. |
| TikTok or Instagram extraction fails | Update yt-dlp first, since these sites change often. Then check that the post opens in a browser without signing in. |
| A tool update fails | Close active jobs and check that you can write to the tool's folder. A bundled copy takes priority over a system installation. |
| Conversion fails or stops | Check free space on the destination drive. Try **CPU** under **Настройки → H.264** if hardware encoding fails. |

To update the bundled yt-dlp, use **Настройки → Обновить yt-dlp** or run this command from the app folder while the app is closed.

```powershell
.\yt-dlp.exe -U
```

To refresh all tools, extract a new portable package into a fresh folder or repeat the manual setup.

## Build from source

Only developers need this section. Downloading, cutting and conversion live in [grab-engine](https://github.com/evyz/grab-engine), which Cargo fetches at the tag set in `Cargo.toml`. This project contains the window, presets, history, settings and translations.

Install stable Rust with the MSVC toolchain, Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK, or use Rust GNU with MinGW-w64 on `PATH`. Packaging requires PowerShell 7 and `curl.exe`. Run from the project root.

```powershell
rustup component add rustfmt clippy
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
pwsh -NoProfile -File .\scripts\package.ps1
```

The packaging script writes the standalone EXE, portable ZIP, and `SHA256SUMS.txt` to `dist`. The portable folder includes `SOURCES.txt` with tool versions and hashes. Tests with real media files are part of grab-engine.

## GitHub Actions

The [Windows workflow](.github/workflows/windows.yml) runs on pushes, pull requests, and manual dispatch. Open **Actions → Windows x64 → a completed run → Artifacts**. Choose **MediaDownloader-Windows-x64** for the portable package or **MediaDownloader-EXE** for the app alone.

Pushing a version tag such as `v0.2.3` also triggers release publication. The release job requires `contents: write`. Review [third-party notices](THIRD-PARTY.md) before distributing binaries.
