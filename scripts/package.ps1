param([switch]$ToolsOnly)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$cache = New-Item -Force -ItemType Directory .tools
$out = New-Item -Force -ItemType Directory dist/MediaDownloader
function Get-ReleaseFile($repo,$name) {
    $headers = @{}
    if ($env:GITHUB_TOKEN) { $headers.Authorization = "Bearer $env:GITHUB_TOKEN" }
    $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers $headers
    $asset = $release.assets | Where-Object name -eq $name
    if ($asset.digest -notmatch '^sha256:([a-f0-9]{64})$') { throw "No SHA256 for $name" }
    $hash = $Matches[1]
    $file = Join-Path $cache $name
    if (!(Test-Path $file) -or (Get-FileHash $file).Hash -ne $hash) {
        curl.exe -fLsS --retry 3 -o $file $asset.browser_download_url
        if ($LASTEXITCODE -or (Get-FileHash $file).Hash -ne $hash) { throw "Failed verification: $name" }
    }
    "$repo $($release.tag_name) $name $hash $($asset.browser_download_url)" | Add-Content "$out/SOURCES.txt"
    return $file
}
'Third party releases and SHA256' | Set-Content "$out/SOURCES.txt"
Copy-Item (Get-ReleaseFile yt-dlp/yt-dlp yt-dlp.exe) $out -Force
Expand-Archive (Get-ReleaseFile denoland/deno deno-x86_64-pc-windows-msvc.zip) "$cache/deno" -Force
Copy-Item "$cache/deno/deno.exe" $out -Force
Expand-Archive (Get-ReleaseFile BtbN/FFmpeg-Builds ffmpeg-master-latest-win64-gpl.zip) "$cache/ff" -Force
foreach ($name in 'ffmpeg.exe','ffprobe.exe') { Copy-Item "$cache/ff/*/bin/$name" $out -Force }
Copy-Item "$cache/ff/*/LICENSE*" $out -Force
if ($ToolsOnly) { return }
Copy-Item target/release/media-downloader.exe dist/MediaDownloader.exe -Force
Copy-Item dist/MediaDownloader.exe,README.md,THIRD-PARTY.md $out -Force
Compress-Archive -Path $out.FullName -DestinationPath dist/MediaDownloader-Windows-x64.zip -CompressionLevel Fastest -Force
Get-FileHash dist/*.exe,dist/*.zip | ForEach-Object { "$($_.Hash)  $(Split-Path $_.Path -Leaf)" } | Set-Content dist/SHA256SUMS.txt -Encoding ascii
