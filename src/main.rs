// YoutubeDL Studio — interface graphique locale pour yt-dlp.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod session;
mod trim;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------------------
// Localisation des outils
// ---------------------------------------------------------------------------
// Les outils (yt-dlp, ffmpeg, Deno) sont téléchargés par l'app au premier
// lancement dans %LOCALAPPDATA%\local.youtubedl.studio\bin (dossier inscriptible :
// yt-dlp peut s'y mettre à jour). Sinon on prend ceux à côté de l'exe ou du PATH.

fn data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("local.youtubedl.studio")
}

fn tools_dir() -> PathBuf {
    data_dir().join("bin")
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

fn which(name: &str) -> Option<PathBuf> {
    let exts = ["", ".exe", ".cmd", ".bat"];
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for ext in exts {
            let p = dir.join(format!("{name}{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Cherche `name.exe` : dossier des outils de l'app, puis à côté de l'exe, puis PATH.
fn find_tool(name: &str) -> Option<PathBuf> {
    let file = format!("{name}.exe");
    [Some(tools_dir()), exe_dir()]
        .into_iter()
        .flatten()
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
        .or_else(|| which(name))
}

fn ytdlp_path() -> PathBuf {
    find_tool("yt-dlp").unwrap_or_else(|| PathBuf::from("yt-dlp"))
}

fn ffmpeg_path() -> PathBuf {
    find_tool("ffmpeg").unwrap_or_else(|| PathBuf::from("ffmpeg"))
}

/// Runtime JavaScript dont yt-dlp a besoin pour YouTube : Deno de préférence, sinon Node.
fn js_runtime() -> Option<(&'static str, PathBuf)> {
    find_tool("deno")
        .map(|p| ("deno", p))
        .or_else(|| which("node").map(|p| ("node", p)))
}

/// Arguments communs : runtime JavaScript et emplacement de ffmpeg.
fn common_args() -> Vec<String> {
    let mut a = Vec::new();
    if let Some((kind, path)) = js_runtime() {
        a.push("--js-runtimes".into());
        a.push(format!("{kind}:{}", path.display()));
    }
    if let Some(dir) = find_tool("ffmpeg").and_then(|p| p.parent().map(Path::to_path_buf)) {
        a.push("--ffmpeg-location".into());
        a.push(dir.to_string_lossy().into_owned());
    }
    a
}

fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    c.env("PYTHONUTF8", "1").env("PYTHONIOENCODING", "utf-8");
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

fn ytdlp() -> Command {
    let mut c = command(ytdlp_path());
    c.args(common_args());
    c
}

fn first_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).lines().next().unwrap_or("").trim().to_string()
}

// ---------------------------------------------------------------------------
// Commandes : état des outils
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolStatus {
    ytdlp: Option<String>,
    ffmpeg: Option<String>,
    js_runtime: Option<String>,
    missing: Vec<String>,
    browsers: Vec<String>,
    default_dir: String,
}

fn tool_status() -> ToolStatus {
    let ytdlp = find_tool("yt-dlp").and_then(|p| {
        command(p)
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| first_line(&o.stdout))
    });
    let ffmpeg = find_tool("ffmpeg").and_then(|p| {
        command(p)
            .args(["-hide_banner", "-version"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                let l = first_line(&o.stdout);
                l.split_whitespace().nth(2).unwrap_or(&l).to_string()
            })
    });
    let js_runtime = js_runtime().map(|(k, _)| k.to_string());
    let mut missing = Vec::new();
    if ytdlp.is_none() {
        missing.push("ytdlp".into());
    }
    if ffmpeg.is_none() || find_tool("ffprobe").is_none() {
        missing.push("ffmpeg".into());
    }
    if js_runtime.is_none() {
        missing.push("deno".into());
    }
    let default_dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    ToolStatus { ytdlp, ffmpeg, js_runtime, missing, browsers: session::installed_browsers(), default_dir }
}

#[tauri::command]
async fn check_tools() -> ToolStatus {
    tauri::async_runtime::spawn_blocking(tool_status)
        .await
        .unwrap_or(ToolStatus {
            ytdlp: None,
            ffmpeg: None,
            js_runtime: None,
            missing: vec!["ytdlp".into(), "ffmpeg".into(), "deno".into()],
            browsers: vec![],
            default_dir: String::new(),
        })
}

// ---------------------------------------------------------------------------
// Installation des composants au premier lancement
// ---------------------------------------------------------------------------

const URL_YTDLP: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
const URL_FFMPEG: &str = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
const URL_DENO: &str = "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SetupProgress {
    component: String,
    status: String, // "downloading" | "extracting" | "done" | "error"
    downloaded: u64,
    total: Option<u64>,
    message: Option<String>,
}

/// Télécharge `url` dans `dest` en signalant la progression.
fn download(app: &AppHandle, component: &str, url: &str, dest: &Path) -> Result<(), String> {
    let resp = ureq::get(url)
        .set("User-Agent", "YoutubeDL-Studio")
        .call()
        .map_err(|e| format!("Téléchargement impossible ({url}) : {e}"))?;
    let total = resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok());
    let mut reader = resp.into_reader();
    let tmp = dest.with_extension("part");
    let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    let mut last = std::time::Instant::now();
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Connexion interrompue : {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if last.elapsed().as_millis() >= 150 {
            last = std::time::Instant::now();
            let _ = app.emit(
                "setup-progress",
                SetupProgress { component: component.into(), status: "downloading".into(), downloaded: done, total, message: None },
            );
        }
    }
    drop(file);
    if let Some(t) = total {
        if done != t {
            let _ = std::fs::remove_file(&tmp);
            return Err("Téléchargement incomplet, réessayez.".into());
        }
    }
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

/// Extrait de l'archive les fichiers dont le nom (sans dossier) est dans `wanted`.
fn extract(zip_path: &Path, wanted: &[&str], out_dir: &Path) -> Result<(), String> {
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("Archive invalide : {e}"))?;
    let mut found = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().rsplit('/').next().unwrap_or("").to_string();
        if wanted.contains(&name.as_str()) {
            let target = out_dir.join(&name);
            let tmp = target.with_extension("new");
            let mut out = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            drop(out);
            std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
            found += 1;
        }
    }
    if found < wanted.len() {
        return Err(format!("Fichiers introuvables dans l'archive : {}", wanted.join(", ")));
    }
    Ok(())
}

fn install_one(app: &AppHandle, component: &str) -> Result<(), String> {
    let dir = tools_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Impossible de créer {} : {e}", dir.display()))?;
    let emit = |status: &str| {
        let _ = app.emit(
            "setup-progress",
            SetupProgress { component: component.into(), status: status.into(), downloaded: 0, total: None, message: None },
        );
    };
    match component {
        "ytdlp" => download(app, component, URL_YTDLP, &dir.join("yt-dlp.exe"))?,
        "ffmpeg" | "deno" => {
            let (url, wanted): (&str, &[&str]) = if component == "ffmpeg" {
                (URL_FFMPEG, &["ffmpeg.exe", "ffprobe.exe"])
            } else {
                (URL_DENO, &["deno.exe"])
            };
            let zip_path = dir.join(format!("{component}.zip"));
            download(app, component, url, &zip_path)?;
            emit("extracting");
            let r = extract(&zip_path, wanted, &dir);
            let _ = std::fs::remove_file(&zip_path);
            r?;
        }
        _ => return Err(format!("Composant inconnu : {component}")),
    }
    emit("done");
    Ok(())
}

#[tauri::command]
async fn install_tools(app: AppHandle, components: Vec<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut errors = Vec::new();
        for c in &components {
            if let Err(e) = install_one(&app, c) {
                let _ = app.emit(
                    "setup-progress",
                    SetupProgress { component: c.clone(), status: "error".into(), downloaded: 0, total: None, message: Some(e.clone()) },
                );
                errors.push(e);
            }
        }
        if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn update_ytdlp() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let out = command(ytdlp_path()).arg("-U").output().map_err(|e| e.to_string())?;
        let mut text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        // Installé via pip : -U ne fonctionne pas, on passe par pip.
        if text.to_lowercase().contains("pip") {
            let py = ytdlp_path()
                .parent()
                .and_then(|scripts| scripts.parent())
                .map(|p| p.join("python.exe"))
                .filter(|p| p.is_file())
                .unwrap_or_else(|| PathBuf::from("python"));
            let out = command(py)
                .args(["-m", "pip", "install", "-U", "yt-dlp[default]"])
                .output()
                .map_err(|e| e.to_string())?;
            text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if !out.status.success() {
                return Err(text);
            }
        }
        Ok(text)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Commandes : analyse d'un lien
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    url: String,
    title: String,
    duration: Option<f64>,
    thumbnail: Option<String>,
    uploader: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaInfo {
    kind: String, // "video" | "playlist"
    title: String,
    uploader: Option<String>,
    duration: Option<f64>,
    thumbnail: Option<String>,
    url: String,
    heights: Vec<u32>,
    filesize: Option<f64>,
    entries: Vec<Entry>,
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).filter(|x| !x.is_empty()).map(str::to_string)
}

fn best_thumb(v: &Value) -> Option<String> {
    if let Some(t) = s(v, "thumbnail") {
        return Some(t);
    }
    let thumbs = v.get("thumbnails")?.as_array()?;
    thumbs.iter().rev().find_map(|t| s(t, "url"))
}

fn entry_from(v: &Value) -> Option<Entry> {
    let id = s(v, "id");
    let is_yt = s(v, "ie_key").map(|k| k.starts_with("Youtube")).unwrap_or(false);
    let url = s(v, "webpage_url")
        .or_else(|| s(v, "url").filter(|u| u.starts_with("http")))
        .or_else(|| id.clone().filter(|_| is_yt).map(|i| format!("https://www.youtube.com/watch?v={i}")))
        .or_else(|| s(v, "url"))?;
    let thumbnail = if is_yt {
        id.as_ref().map(|i| format!("https://i.ytimg.com/vi/{i}/mqdefault.jpg"))
    } else {
        best_thumb(v)
    };
    Some(Entry {
        url,
        title: s(v, "title").unwrap_or_else(|| id.unwrap_or_else(|| "Sans titre".into())),
        duration: v.get("duration").and_then(Value::as_f64),
        thumbnail,
        uploader: s(v, "uploader").or_else(|| s(v, "channel")),
    })
}

/// Aplati les playlists imbriquées (ex. onglets d'une chaîne).
fn collect_entries(v: &Value, out: &mut Vec<Entry>) {
    if let Some(list) = v.get("entries").and_then(Value::as_array) {
        for e in list {
            if e.get("entries").is_some() {
                collect_entries(e, out);
            } else if let Some(en) = entry_from(e) {
                out.push(en);
            }
        }
    }
}

#[tauri::command]
async fn analyze(app: AppHandle, url: String, cookies_browser: Option<String>) -> Result<MediaInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut c = ytdlp();
        c.args(["-J", "--flat-playlist", "--no-warnings"]);
        let session = session::resolve(&app, cookies_browser.as_deref().unwrap_or(""))?;
        c.args(&session.args);
        c.arg("--").arg(url.trim());
        let out = c.output().map_err(|e| format!("Impossible de lancer yt-dlp : {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let msg = err
                .lines()
                .rev()
                .find(|l| l.contains("ERROR"))
                .unwrap_or_else(|| err.lines().last().unwrap_or("Erreur inconnue"));
            return Err(msg.replace("ERROR: ", "").trim().to_string());
        }
        let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("Réponse illisible : {e}"))?;
        let is_playlist = v.get("_type").and_then(Value::as_str) == Some("playlist") || v.get("entries").is_some();

        if is_playlist {
            let mut entries = Vec::new();
            collect_entries(&v, &mut entries);
            let thumbnail = best_thumb(&v).or_else(|| entries.first().and_then(|e| e.thumbnail.clone()));
            Ok(MediaInfo {
                kind: "playlist".into(),
                title: s(&v, "title").unwrap_or_else(|| "Playlist".into()),
                uploader: s(&v, "uploader").or_else(|| s(&v, "channel")),
                duration: None,
                thumbnail,
                url: s(&v, "webpage_url").unwrap_or(url),
                heights: vec![],
                filesize: None,
                entries,
            })
        } else {
            let mut heights: Vec<u32> = v
                .get("formats")
                .and_then(Value::as_array)
                .map(|fs| {
                    fs.iter()
                        .filter(|f| f.get("vcodec").and_then(Value::as_str) != Some("none"))
                        .filter_map(|f| f.get("height").and_then(Value::as_u64))
                        .map(|h| h as u32)
                        .collect::<HashSet<_>>()
                        .into_iter()
                        .collect()
                })
                .unwrap_or_default();
            heights.sort_unstable_by(|a, b| b.cmp(a));
            Ok(MediaInfo {
                kind: "video".into(),
                title: s(&v, "title").unwrap_or_else(|| "Sans titre".into()),
                uploader: s(&v, "uploader").or_else(|| s(&v, "channel")),
                duration: v.get("duration").and_then(Value::as_f64),
                thumbnail: best_thumb(&v),
                url: s(&v, "webpage_url").unwrap_or(url),
                heights,
                filesize: v
                    .get("filesize_approx")
                    .or_else(|| v.get("filesize"))
                    .and_then(Value::as_f64),
                entries: vec![],
            })
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Commandes : téléchargement
// ---------------------------------------------------------------------------

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct JobRequest {
    id: String,
    url: String,
    dest: String,
    subfolder: Option<String>,
    index: Option<u32>,
    mode: String,
    quality: String,
    container: String,
    compat: bool,
    audio_format: String,
    audio_quality: String,
    template: String,
    embed_thumbnail: bool,
    embed_metadata: bool,
    embed_chapters: bool,
    subtitles: bool,
    sub_langs: String,
    sponsorblock: bool,
    cookies_browser: String,
    rate_limit: String,
    fragments: u32,
    section_start: String,
    section_end: String,
    keep_mtime: bool,
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct Progress {
    id: String,
    status: String,
    percent: Option<f64>,
    downloaded: Option<f64>,
    total: Option<f64>,
    speed: Option<f64>,
    eta: Option<f64>,
    stream: u32,
    title: Option<String>,
    stage: Option<String>,
    file: Option<String>,
    resolution: Option<String>, // réellement obtenue, ex. « 1080p60 »
    message: Option<String>,
}

struct Running {
    pid: u32,
    cancelled: bool,
}

#[derive(Default)]
struct Downloads(Arc<Mutex<HashMap<String, Running>>>);

fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c })
        .collect();
    let t = cleaned.trim().trim_end_matches('.').trim();
    if t.is_empty() { "Playlist".into() } else { t.chars().take(120).collect() }
}

/// Critères de choix de la vidéo. L'ordre compte : la résolution et la fluidité
/// passent toujours avant le codec, sinon « compatible » finit en 360p.
fn video_sort(j: &JobRequest) -> String {
    let res = match j.quality.parse::<u32>() {
        Ok(h) => format!("res:{h}"),
        Err(_) => "res".into(),
    };
    let codecs = match (j.compat, j.container.as_str()) {
        (false, _) => "",
        (true, "webm") => ",vcodec:vp9,acodec:opus",
        (true, _) => ",vcodec:h264,acodec:m4a",
    };
    format!("{res},fps{codecs}")
}

fn build_args(j: &JobRequest) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    let mut push = |xs: &[&str]| a.extend(xs.iter().map(|x| x.to_string()));

    push(&["--no-playlist", "--newline", "--progress", "--no-colors", "--no-simulate"]);
    push(&[
        "--progress-template",
        "download:PROG|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(info.format_id)s|%(info.title)s",
        "--progress-template",
        "postprocess:PP|%(progress.status)s|%(progress.postprocessor)s",
        "--print",
        "after_move:FILE|%(filepath)s",
        "--print",
        "after_move:RES|%(height)s|%(fps)s",
    ]);

    // Nom de fichier
    let name = match j.template.as_str() {
        "title_id" => "%(title)s [%(id)s]",
        "channel_title" => "%(uploader)s - %(title)s",
        "date_title" => "%(upload_date>%Y-%m-%d)s - %(title)s",
        _ => "%(title)s",
    };
    let mut out = String::new();
    if let Some(sf) = j.subfolder.as_deref().filter(|x| !x.trim().is_empty()) {
        out.push_str(&sanitize(sf).replace('%', "%%"));
        out.push('/');
    }
    if let Some(i) = j.index {
        out.push_str(&format!("{i:03} - "));
    }
    out.push_str(name);
    out.push_str(".%(ext)s");
    push(&["-P", &j.dest, "-o", &out]);

    if j.mode == "audio" {
        push(&["-f", "ba/b", "-x"]);
        if j.audio_format != "best" {
            push(&["--audio-format", &j.audio_format]);
        }
        let q = if j.audio_quality == "0" { "0".to_string() } else { format!("{}K", j.audio_quality) };
        push(&["--audio-quality", &q]);
        if j.embed_thumbnail && j.audio_format != "wav" {
            push(&["--embed-thumbnail"]);
        }
    } else {
        push(&["-f", "bv*+ba/b"]);
        push(&["-S", &video_sort(j)]);
        push(&["--merge-output-format", &j.container]);
        if j.embed_thumbnail && j.container != "webm" {
            push(&["--embed-thumbnail"]);
        }
        if j.subtitles {
            let langs = if j.sub_langs.trim().is_empty() { "fr,en" } else { j.sub_langs.trim() };
            push(&["--write-subs", "--write-auto-subs", "--sub-langs", langs, "--embed-subs"]);
        }
    }

    if j.embed_metadata {
        push(&["--embed-metadata"]);
    }
    if j.embed_chapters {
        push(&["--embed-chapters"]);
    }
    if j.sponsorblock {
        push(&["--sponsorblock-remove", "sponsor,selfpromo,interaction"]);
    }
    if !j.rate_limit.trim().is_empty() {
        push(&["-r", j.rate_limit.trim()]);
    }
    if j.fragments > 1 {
        push(&["-N", &j.fragments.to_string()]);
    }
    if !j.keep_mtime {
        push(&["--no-mtime"]);
    }
    push(&["--", &j.url]);
    a
}

/// Dossier de travail d'un extrait, effacé quoi qu'il arrive.
struct WorkDir(PathBuf);

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn num(x: &str) -> Option<f64> {
    x.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn pp_label(pp: &str) -> String {
    match pp {
        "Merger" => "Fusion audio + vidéo",
        "ExtractAudio" => "Conversion audio",
        "EmbedThumbnail" => "Ajout de la miniature",
        "FFmpegMetadata" | "Metadata" => "Ajout des métadonnées",
        "EmbedSubtitle" => "Ajout des sous-titres",
        "SponsorBlock" | "ModifyChapters" => "Suppression des sponsors",
        "MoveFiles" => "Finalisation",
        _ => "Traitement",
    }
    .to_string()
}

#[tauri::command]
async fn start_download(app: AppHandle, state: State<'_, Downloads>, mut job: JobRequest) -> Result<(), String> {
    let section = trim::Section::parse(&job.section_start, &job.section_end)?;
    let (app2, source) = (app.clone(), job.cookies_browser.clone());
    let session = tauri::async_runtime::spawn_blocking(move || session::resolve(&app2, &source))
        .await
        .map_err(|e| e.to_string())??;
    // Un extrait est préparé à part : la vidéo complète éventuellement déjà
    // présente dans le dossier de destination n'est ni reprise ni écrasée.
    let dest = PathBuf::from(&job.dest);
    let work = section.map(|_| WorkDir(dest.join(format!(".extrait-{}", sanitize(&job.id)))));
    if let Some(w) = &work {
        std::fs::create_dir_all(&w.0).map_err(|e| format!("Impossible d'écrire dans {} : {e}", dest.display()))?;
        job.dest = w.0.to_string_lossy().into_owned();
    }
    let args = build_args(&job);
    let mut child = ytdlp()
        .args(&session.args)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| format!("Impossible de lancer yt-dlp : {e}"))?;

    let id = job.id.clone();
    let map = state.0.clone();
    map.lock().unwrap().insert(id.clone(), Running { pid: child.id(), cancelled: false });

    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    // stderr : on garde les erreurs pour l'affichage.
    let errors = Arc::new(Mutex::new(Vec::<String>::new()));
    let errs2 = errors.clone();
    let err_thread = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            let l = line.trim().to_string();
            if !l.is_empty() && !l.starts_with("WARNING") {
                let mut e = errs2.lock().unwrap();
                e.push(l);
                if e.len() > 20 {
                    e.remove(0);
                }
            }
        }
    });

    std::thread::spawn(move || {
        let emit = |p: &Progress| {
            let _ = app.emit("dl-progress", p.clone());
        };
        let mut p = Progress { id: id.clone(), status: "starting".into(), ..Default::default() };
        emit(&p);

        let mut last_format = String::new();
        let mut last_emit = std::time::Instant::now() - std::time::Duration::from_secs(1);
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(rest) = line.strip_prefix("PROG|") {
                let f: Vec<&str> = rest.splitn(8, '|').collect();
                if f.len() < 8 {
                    continue;
                }
                if f[6] != last_format {
                    last_format = f[6].to_string();
                    p.stream += 1;
                }
                p.status = "downloading".into();
                p.stage = None;
                p.title = Some(f[7].to_string()).filter(|t| t != "NA");
                p.downloaded = num(f[1]);
                p.total = num(f[2]).or_else(|| num(f[3]));
                p.speed = num(f[4]);
                p.eta = num(f[5]);
                p.percent = match (p.downloaded, p.total) {
                    (Some(d), Some(t)) if t > 0.0 => Some((d / t * 100.0).min(100.0)),
                    _ => None,
                };
                // Limite le flux d'événements (~8/s), sauf à la fin d'un flux.
                if f[0] == "finished" || last_emit.elapsed().as_millis() >= 120 {
                    last_emit = std::time::Instant::now();
                    emit(&p);
                }
            } else if let Some(rest) = line.strip_prefix("PP|") {
                let f: Vec<&str> = rest.splitn(2, '|').collect();
                if f.len() == 2 && f[0] == "started" {
                    p.status = "processing".into();
                    p.stage = Some(pp_label(f[1]));
                    p.speed = None;
                    p.eta = None;
                    emit(&p);
                }
            } else if let Some(file) = line.strip_prefix("FILE|") {
                p.file = Some(file.trim().to_string());
            } else if let Some((h, fps)) = line.strip_prefix("RES|").and_then(|x| x.split_once('|')) {
                p.resolution = num(h).map(|h| match num(fps) {
                    Some(f) if f > 31.0 => format!("{h}p{f:.0}"),
                    _ => format!("{h}p"),
                });
            }
        }

        let status = child.wait();
        drop(session);
        let _ = err_thread.join();
        let is_cancelled = map.lock().unwrap().get(&id).map(|r| r.cancelled).unwrap_or(false);
        let downloaded = status.map(|s| s.success()).unwrap_or(false);

        let mut cut = Ok(());
        if let (true, false, Some(section), Some(w), Some(file)) = (downloaded, is_cancelled, section, &work, p.file.clone()) {
            p.status = "processing".into();
            p.speed = None;
            p.eta = None;
            let src = PathBuf::from(&file);
            let sub = src.parent().and_then(|d| d.strip_prefix(&w.0).ok()).unwrap_or(Path::new(""));
            let mut shown = -1;
            let result = trim::cut(&src, section, &dest.join(sub), &mut |pid, done| {
                if let Some(pid) = pid {
                    // « Annuler » arrête maintenant ffmpeg.
                    if let Some(r) = map.lock().unwrap().get_mut(&id) {
                        r.pid = pid;
                        if r.cancelled {
                            kill(pid);
                        }
                    }
                }
                let pct = (done * 100.0) as i32;
                if pct != shown {
                    shown = pct;
                    p.stage = Some(format!("Découpage de l'extrait {pct} %"));
                    emit(&p);
                }
            });
            cut = result.map(|f| p.file = Some(f.to_string_lossy().into_owned()));
        }
        drop(work);
        let cancelled = map.lock().unwrap().remove(&id).map(|r| r.cancelled).unwrap_or(false);

        p.speed = None;
        p.eta = None;
        p.stage = None;
        if cancelled {
            p.status = "cancelled".into();
        } else if downloaded {
            match cut {
                Ok(()) => {
                    p.status = "done".into();
                    p.percent = Some(100.0);
                }
                Err(e) => {
                    p.status = "error".into();
                    p.message = Some(e);
                }
            }
        } else {
            let e = errors.lock().unwrap();
            let msg = e
                .iter()
                .rev()
                .find(|l| l.starts_with("ERROR"))
                .or_else(|| e.last())
                .cloned()
                .unwrap_or_else(|| "Échec du téléchargement".into());
            p.status = "error".into();
            p.message = Some(msg.replace("ERROR: ", ""));
        }
        emit(&p);
    });
    Ok(())
}

/// Tue un processus et ses enfants (yt-dlp lance ffmpeg).
fn kill(pid: u32) {
    let _ = command("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).status();
}

#[tauri::command]
fn cancel_download(state: State<Downloads>, id: String) {
    let mut map = state.0.lock().unwrap();
    if let Some(r) = map.get_mut(&id) {
        r.cancelled = true;
        kill(r.pid);
    }
}

// ---------------------------------------------------------------------------
// Commandes : utilitaires
// ---------------------------------------------------------------------------

#[tauri::command]
async fn pick_folder(start: Option<String>) -> Option<String> {
    let mut d = rfd::AsyncFileDialog::new().set_title("Choisir le dossier de destination");
    if let Some(s) = start.filter(|s| Path::new(s).is_dir()) {
        d = d.set_directory(s);
    }
    d.pick_folder().await.map(|f| f.path().to_string_lossy().into_owned())
}

#[tauri::command]
fn open_path(path: String, select: bool) -> Result<(), String> {
    let mut c = Command::new("explorer");
    #[cfg(windows)]
    {
        if select {
            c.raw_arg(format!("/select,\"{}\"", path.replace('/', "\\")));
        } else {
            c.arg(path.replace('/', "\\"));
        }
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn read_clipboard() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

fn main() {
    session::clean_leftovers();
    tauri::Builder::default()
        .manage(Downloads::default())
        .invoke_handler(tauri::generate_handler![
            check_tools,
            install_tools,
            update_ytdlp,
            session::session_sources,
            session::youtube_status,
            session::youtube_login,
            session::youtube_logout,
            analyze,
            start_download,
            cancel_download,
            pick_folder,
            open_path,
            read_clipboard
        ])
        .on_window_event(|w, e| {
            // Ne pas laisser tourner l'app pour une fenêtre YouTube restée ouverte.
            if w.label() == "main" && matches!(e, tauri::WindowEvent::Destroyed) {
                w.app_handle().exit(0);
            }
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de YoutubeDL Studio");
}
