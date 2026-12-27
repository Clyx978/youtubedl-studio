// YoutubeDL Studio — interface graphique locale pour yt-dlp.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod guard;
mod session;
mod trim;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use tauri::utils::config::WindowConfig;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WebviewWindowBuilder};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Langue de l'app, pour les fenêtres de Windows. Le reste est traduit dans
/// l'interface (ui/i18n.js) : les messages renvoyés par le moteur sont en français.
static LANG: Mutex<String> = Mutex::new(String::new());

#[tauri::command]
fn set_language(lang: String) {
    *LANG.lock().unwrap_or_else(|e| e.into_inner()) = lang;
}

/// Choisit parmi [français, anglais, espagnol, allemand, portugais].
fn tr(texts: [&'static str; 5]) -> &'static str {
    let lang = LANG.lock().unwrap_or_else(|e| e.into_inner());
    let i = ["fr", "en", "es", "de", "pt"].iter().position(|l| *l == lang.as_str());
    texts[i.unwrap_or(0)]
}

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
    // Une entrée vide ou relative désignerait le dossier courant, quel qu'il soit.
    for dir in std::env::split_paths(&path).filter(|d| d.is_absolute()) {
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

/// Première version de yt-dlp qui connaît `--js-runtimes`.
const MIN_YTDLP: [u32; 3] = [2025, 11, 12];

/// Version d'un outil : le mot `word` de la première ligne qu'il affiche.
fn version_of(path: &Path, args: &[&str], word: usize) -> Option<String> {
    // Même fichier : même version. Évite de relancer yt-dlp (1 s) à chaque vérification.
    static KNOWN: Mutex<Vec<(PathBuf, u64, std::time::SystemTime, String)>> = Mutex::new(Vec::new());
    let id = std::fs::metadata(path).ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
    if let Some((len, date)) = id {
        if let Some(k) = KNOWN.lock().unwrap().iter().find(|k| k.0 == path && k.1 == len && k.2 == date) {
            return Some(k.3.clone());
        }
    }
    let temp = TempDir::new();
    let run = || in_temp(command(path), &temp).args(args).output().ok();
    // yt-dlp.exe plante parfois au démarrage : un second essai avant de le croire cassé.
    let o = run().and_then(|o| if o.status.success() { Some(o) } else { run() }).filter(|o| o.status.success())?;
    let l = first_line(&o.stdout);
    let version = l.split_whitespace().nth(word).unwrap_or(&l).to_string();
    if let Some((len, date)) = id {
        KNOWN.lock().unwrap().push((path.into(), len, date, version.clone()));
    }
    Some(version)
}

fn at_least(version: &str, min: [u32; 3]) -> bool {
    let mut parts = version.trim_start_matches('v').split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    [parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0)] >= min
}

fn ytdlp_path() -> PathBuf {
    find_tool("yt-dlp").unwrap_or_else(|| PathBuf::from("yt-dlp"))
}

fn ffmpeg_path() -> PathBuf {
    find_tool("ffmpeg").unwrap_or_else(|| PathBuf::from("ffmpeg"))
}

/// Runtime JavaScript dont yt-dlp a besoin pour YouTube : Deno de préférence, sinon
/// Node. yt-dlp refuse les anciennes versions : elles comptent comme absentes.
fn js_runtime() -> Option<(&'static str, PathBuf)> {
    static CHECKED: Mutex<Option<(&'static str, PathBuf)>> = Mutex::new(None);
    let mut checked = CHECKED.lock().unwrap_or_else(|e| e.into_inner());
    if !checked.as_ref().is_some_and(|(_, p)| p.is_file()) {
        let ok = |p: &PathBuf, word, min| version_of(p, &["--version"], word).is_some_and(|v| at_least(&v, min));
        *checked = find_tool("deno")
            .filter(|p| ok(p, 1, [2, 3, 0]))
            .map(|p| ("deno", p))
            .or_else(|| which("node").filter(|p| ok(p, 0, [22, 0, 0])).map(|p| ("node", p)));
    }
    checked.clone()
}

/// Arguments communs : encodage, runtime JavaScript et emplacement de ffmpeg.
fn common_args() -> Vec<String> {
    // La configuration personnelle de yt-dlp pourrait changer le résultat ; et sans
    // `--encoding`, yt-dlp.exe écrit les accents dans l'encodage de Windows.
    let mut a: Vec<String> = vec!["--ignore-config".into(), "--encoding".into(), "utf-8".into()];
    // Seulement celui choisi ici : yt-dlp chercherait aussi un Deno, même dans le dossier courant.
    a.push("--no-js-runtimes".into());
    if let Some((kind, path)) = js_runtime() {
        a.push("--js-runtimes".into());
        a.push(format!("{kind}:{}", path.display()));
    }
    // Un yt-dlp installé par pip peut ne pas avoir ce module, sans lequel YouTube ne
    // donne que peu de formats. yt-dlp.exe l'a déjà et ne télécharge rien.
    a.extend(["--remote-components".into(), "ejs:github".into()]);
    if ipv6_broken() {
        a.push("--force-ipv4".into());
    }
    // Jamais le vrai ffmpeg (voir guard.rs) : si la garde manque, yt-dlp se passe de lui.
    let _ = guard::prepare(&guard::dir());
    a.push("--ffmpeg-location".into());
    a.push(guard::dir().to_string_lossy().into_owned());
    a
}

/// L'IPv6 de cette connexion ne mène nulle part, alors que l'IPv4 marche ? Un navigateur change de
/// chemin aussitôt ; yt-dlp attend 20 s à chaque adresse, plusieurs fois : il semble bloqué.
fn ipv6_broken() -> bool {
    static CHECKED: Mutex<Option<(std::time::Instant, bool)>> = Mutex::new(None);
    let mut checked = CHECKED.lock().unwrap_or_else(|e| e.into_inner());
    // Revu de temps en temps : un portable change de réseau.
    if let Some((_, broken)) = checked.filter(|(t, _)| t.elapsed().as_secs() < 600) {
        return broken;
    }
    let proxy = ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"].iter().any(|k| std::env::var_os(k).is_some());
    // Avec un proxy, c'est lui qui choisit le chemin.
    let broken = !proxy && windows_proxy().is_none() && {
        let all = ("www.youtube.com", 443).to_socket_addrs().map(Vec::from_iter).unwrap_or_default();
        let (v4, v6): (Vec<_>, Vec<_>) = all.into_iter().partition(|a| a.is_ipv4());
        only_ipv4_works(&v4, &v6)
    };
    *checked = Some((std::time::Instant::now(), broken));
    broken
}

fn only_ipv4_works(v4: &[SocketAddr], v6: &[SocketAddr]) -> bool {
    // Une vraie page : parfois la connexion s'ouvre, puis plus rien n'arrive.
    let works = |to: &[SocketAddr]| {
        let (Some(&to), Ok(tls)) = (to.first(), ureq::native_tls::TlsConnector::new()) else { return false };
        let agent = ureq::AgentBuilder::new()
            .tls_connector(Arc::new(tls))
            .timeout(std::time::Duration::from_secs(3))
            .redirects(0)
            .resolver(move |_: &str| Ok(vec![to]))
            .build();
        !matches!(agent.get("https://www.youtube.com/generate_204").call(), Err(ureq::Error::Transport(_)))
    };
    !v6.is_empty() && !works(v6) && works(v4)
}

fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    c.env("PYTHONUTF8", "1").env("PYTHONIOENCODING", "utf-8");
    // Greffons de yt-dlp, programmes du dossier courant : d'autres que l'utilisateur peuvent
    // en poser là où ils sont cherchés (racine d'un disque, dossier partagé).
    c.env("YTDLP_NO_PLUGINS", "1").env("NoDefaultCurrentDirectoryInExePath", "1");
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

fn ytdlp(temp: &TempDir) -> Command {
    let mut c = command(ytdlp_path());
    c.args(common_args());
    let ffmpeg = find_tool("ffmpeg").and_then(|p| p.parent().map(Path::to_path_buf));
    c.env(guard::REAL, ffmpeg.unwrap_or_default());
    in_temp(c, temp)
}

fn in_temp(mut c: Command, temp: &TempDir) -> Command {
    if temp.0.is_dir() {
        c.env("TEMP", &temp.0).env("TMP", &temp.0);
    }
    c
}

/// Lance un programme et rend ce qu'il a écrit. Resté muet `start` depuis son lancement, ou `silence`
/// ensuite, il est arrêté avec tout ce qu'il a lancé : `Err(true)` s'il n'avait encore rien écrit.
fn watched(mut c: Command, start: std::time::Duration, silence: std::time::Duration) -> std::io::Result<Result<std::process::Output, bool>> {
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let group = group_with(&child).ok();
    let (tx, rx) = mpsc::channel::<(bool, Vec<u8>)>();
    let read = |mut from: Box<dyn Read + Send>, error: bool| {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut b = [0; 65536];
            while let Ok(n @ 1..) = from.read(&mut b) {
                if tx.send((error, b[..n].to_vec())).is_err() {
                    break;
                }
            }
        });
    };
    read(Box::new(child.stdout.take().unwrap()), false);
    read(Box::new(child.stderr.take().unwrap()), true);
    drop(tx);
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    loop {
        let mute = stdout.is_empty() && stderr.is_empty();
        match rx.recv_timeout(if mute { start } else { silence }) {
            Ok((error, b)) => if error { &mut stderr } else { &mut stdout }.extend(b),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                drop(group);
                let _ = child.kill();
                let _ = child.wait();
                return Ok(Err(mute));
            }
        }
    }
    Ok(Ok(std::process::Output { status: child.wait()?, stdout, stderr }))
}

/// Dossier temporaire d'un yt-dlp. yt-dlp.exe s'y décompresse (30 Mo) et ne
/// nettoie rien quand on l'arrête de force : on l'efface nous-mêmes.
struct TempDir(PathBuf);

fn temp_root() -> PathBuf {
    data_dir().join("tmp")
}

impl TempDir {
    fn new() -> TempDir {
        static N: AtomicU64 = AtomicU64::new(0);
        let d = temp_root().join(format!("{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::create_dir_all(&d);
        TempDir(d)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        remove_dir(&self.0);
    }
}

/// Efface un dossier. Un processus tout juste arrêté peut encore tenir un fichier.
fn remove_dir(path: &Path) -> bool {
    for _ in 0..15 {
        if std::fs::remove_dir_all(path).is_ok() || !path.exists() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    false
}

/// Lignes d'un flux, même mal encodées (`BufRead::lines` s'arrête au premier
/// octet invalide, ce qui ferait échouer yt-dlp en pleine écriture).
fn lines(r: impl Read) -> impl Iterator<Item = String> {
    let mut r = BufReader::new(r);
    std::iter::from_fn(move || {
        let mut b = Vec::new();
        match r.read_until(b'\n', &mut b) {
            Ok(n) if n > 0 => Some(String::from_utf8_lossy(&b).trim_end().to_string()),
            _ => None,
        }
    })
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
    app: &'static str,
    missing: Vec<String>,
    browsers: Vec<String>,
    default_dir: String,
}

fn tool_status() -> ToolStatus {
    // Trop ancien : compté comme absent, l'app installe alors le sien.
    // L'app crée un processus à la fois, et un antivirus relit souvent chacun en entier (ffmpeg : 0,4 s).
    // yt-dlp, le plus long à répondre, part donc le premier, et ffmpeg en dernier.
    let (ytdlp, browsers, js_runtime, ffmpeg, ffprobe) = std::thread::scope(|s| {
        let y = s.spawn(|| find_tool("yt-dlp").and_then(|p| version_of(&p, &["--version"], 0)).filter(|v| at_least(v, MIN_YTDLP)));
        let browsers = session::installed_browsers();
        let j = js_runtime().map(|(k, _)| k.to_string());
        let f = s.spawn(|| find_tool("ffmpeg").and_then(|p| version_of(&p, &["-hide_banner", "-version"], 2)));
        // yt-dlp ne cherche ffprobe qu'à côté de ffmpeg. Lancé aussi : abîmé, il ferait échouer tous les extraits.
        let p = s.spawn(|| find_tool("ffmpeg").and_then(|p| version_of(&p.parent()?.join("ffprobe.exe"), &["-hide_banner", "-version"], 2)));
        (y.join().unwrap_or(None), browsers, j, f.join().unwrap_or(None), p.join().unwrap_or(None))
    });
    let mut missing = Vec::new();
    if ytdlp.is_none() {
        missing.push("ytdlp".into());
    }
    if ffmpeg.is_none() || ffprobe.is_none() {
        missing.push("ffmpeg".into());
    }
    if js_runtime.is_none() {
        missing.push("deno".into());
    }
    let default_dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    ToolStatus { ytdlp, ffmpeg, js_runtime, app: env!("CARGO_PKG_VERSION"), missing, browsers, default_dir }
}

#[tauri::command]
async fn check_tools() -> ToolStatus {
    tauri::async_runtime::spawn_blocking(tool_status)
        .await
        .unwrap_or(ToolStatus {
            ytdlp: None,
            ffmpeg: None,
            js_runtime: None,
            app: env!("CARGO_PKG_VERSION"),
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
const URL_DENO: &str = "https://github.com/denoland/deno/releases/download/v{}/deno-x86_64-pc-windows-msvc.zip";

const URL_FFMPEG_VERSION: &str = "https://www.gyan.dev/ffmpeg/builds/release-version";
const URL_DENO_VERSION: &str = "https://dl.deno.land/release-latest.txt";

// Sommes de contrôle publiées à côté des outils (comme le sha256 du Setup de l'app).
const URL_YTDLP_SUMS: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS";
const URL_FFMPEG_SHA: &str = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip.sha256";

/// Message si un outil téléchargé ne correspond pas à sa somme : on n'installe rien.
const VERIFY_FAILED: &str =
    "La vérification de sécurité du fichier téléchargé a échoué. Réessayez ; si cela se répète, ne l'installez pas.";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SetupProgress {
    component: String,
    status: String, // "downloading" | "extracting" | "done" | "error"
    downloaded: u64,
    total: Option<u64>,
    message: Option<String>,
}

/// Proxy réglé dans Windows, comme le fait yt-dlp : « hôte:port », ou une liste
/// « http=…;https=… ».
fn windows_proxy() -> Option<ureq::Proxy> {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings")
        .ok()?;
    if key.get_value::<u32, _>("ProxyEnable").ok()? == 0 {
        return None;
    }
    ureq::Proxy::new(proxy_address(&key.get_value::<String, _>("ProxyServer").ok()?)?).ok()
}

fn proxy_address(setting: &str) -> Option<String> {
    let list: Vec<&str> = setting.split(';').map(str::trim).filter(|x| !x.is_empty()).collect();
    let of = |kind: &str| list.iter().find_map(|x| x.strip_prefix(kind));
    let address = of("https=").or_else(|| list.iter().copied().find(|x| !x.contains('=')))?;
    Some(if address.contains("://") { address.into() } else { format!("http://{address}") })
}

fn http_get(url: &str) -> Result<ureq::Response, String> {
    // Sans délai maximal, une connexion coupée bloquerait l'installation.
    // TLS de Windows : accepte aussi les antivirus qui inspectent les connexions.
    let tls = ureq::native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    let mut agent = ureq::AgentBuilder::new().try_proxy_from_env(true);
    if let Some(proxy) = windows_proxy() {
        agent = agent.proxy(proxy);
    }
    let agent = agent
        .tls_connector(Arc::new(tls))
        .timeout_connect(std::time::Duration::from_secs(20))
        .timeout_read(std::time::Duration::from_secs(30))
        .https_only(true)
        .build();
    agent
        .get(url)
        .set("User-Agent", "YoutubeDL-Studio")
        .call()
        .map_err(|e| format!("Téléchargement impossible ({url}) : {e}"))
}

/// Bien plus que le plus gros outil : un téléchargement sans fin ne doit pas remplir le disque.
const MAX_SIZE: u64 = 1 << 30;

/// Chaîne de 64 hexadécimaux : un condensé SHA-256.
fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Condensé attendu d'un fichier dans un relevé « hash  nom » (ex. SHA2-256SUMS de yt-dlp).
fn sha256_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut it = line.split_whitespace();
        let hash = it.next().filter(|h| is_sha256(h))?;
        let file = it.last()?.trim_start_matches('*'); // « *nom » = mode binaire
        let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
        (file == name).then(|| hash.to_ascii_lowercase())
    })
}

/// Unique condensé SHA-256 d'un fichier de somme (ffmpeg : hash nu ; Deno : ligne « Hash : <hex> »).
fn only_sha256(text: &str) -> Option<String> {
    text.split_whitespace().find(|t| is_sha256(t)).map(str::to_ascii_lowercase)
}

/// Vérifie qu'un fichier correspond au condensé SHA-256 attendu (comme le Setup de l'app).
fn check_sha256(path: &Path, expected: &str) -> Result<(), String> {
    use sha2::Digest;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let sum: String = sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if sum.eq_ignore_ascii_case(expected) { Ok(()) } else { Err(VERIFY_FAILED.into()) }
}

/// Télécharge `url` dans `dest` en signalant la progression. `verify` : condensé
/// SHA-256 attendu ; à défaut de correspondance, rien n'est installé (fail-closed).
fn download(app: &AppHandle, component: &str, url: &str, dest: &Path, verify: Option<&str>) -> Result<(), String> {
    let resp = http_get(url)?;
    let total = resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok());
    let mut reader = resp.into_reader().take(MAX_SIZE);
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
    if total.is_some_and(|t| done != t) || done == MAX_SIZE {
        let _ = std::fs::remove_file(&tmp);
        return Err("Téléchargement incomplet, réessayez.".into());
    }
    // Avant d'installer : le fichier correspond-il à sa somme publiée ?
    if let Some(want) = verify {
        if let Err(e) = check_sha256(&tmp, want) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    replace_file(&tmp, dest).map_err(|e| e.to_string())
}

/// Met `new` à la place de `target`. Windows refuse d'écraser un programme en cours
/// d'utilisation (une analyse, par exemple), mais accepte de le renommer.
fn replace_file(new: &Path, target: &Path) -> std::io::Result<()> {
    let Err(error) = std::fs::rename(new, target) else { return Ok(()) };
    let stamp = std::time::UNIX_EPOCH.elapsed().map(|d| d.as_millis()).unwrap_or(0);
    let old = target.with_extension(format!("{stamp}.old"));
    std::fs::rename(target, &old).map_err(|_| error)?;
    if let Err(e) = std::fs::rename(new, target) {
        let _ = std::fs::rename(&old, target);
        return Err(e);
    }
    let _ = std::fs::remove_file(&old); // encore utilisé : effacé au prochain lancement
    Ok(())
}

/// Efface les anciens outils remplacés pendant qu'ils servaient, et les restes
/// d'une installation interrompue.
fn clean_old_tools() {
    for f in std::fs::read_dir(tools_dir()).into_iter().flatten().flatten() {
        if f.path().extension().is_some_and(|e| ["old", "part", "zip", "new"].iter().any(|x| e == *x)) {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// Extrait de l'archive les fichiers dont le nom (sans dossier) est dans `wanted`.
fn extract(zip_path: &Path, wanted: &[&str], out_dir: &Path) -> Result<(), String> {
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("Archive invalide : {e}"))?;
    let mut found = 0;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().rsplit('/').next().unwrap_or("").to_string();
        if wanted.contains(&name.as_str()) {
            let target = out_dir.join(&name);
            let tmp = target.with_extension("new");
            let mut out = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
            if std::io::copy(&mut entry.take(MAX_SIZE), &mut out).map_err(|e| e.to_string())? == MAX_SIZE {
                return Err(format!("Archive invalide : {name}"));
            }
            drop(out);
            replace_file(&tmp, &target).map_err(|e| e.to_string())?;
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
        "ytdlp" => {
            // Somme publiée dans le même release (chemin de téléchargement, pas l'API).
            let sums = http_get(URL_YTDLP_SUMS)?.into_string().map_err(|e| e.to_string())?;
            let want = sha256_for(&sums, "yt-dlp.exe").ok_or_else(|| VERIFY_FAILED.to_string())?;
            download(app, component, URL_YTDLP, &dir.join("yt-dlp.exe"), Some(&want))?
        }
        "ffmpeg" | "deno" => {
            let (url, wanted, sum_url): (String, &[&str], String) = if component == "ffmpeg" {
                (URL_FFMPEG.into(), &["ffmpeg.exe", "ffprobe.exe"], URL_FFMPEG_SHA.into())
            } else {
                // La version annoncée, et pas « latest », qui peut en être une autre.
                let version = http_get(URL_DENO_VERSION)?.into_string().map_err(|e| e.to_string())?;
                let [a, b, c] = numbers(&version);
                let url = URL_DENO.replace("{}", &format!("{a}.{b}.{c}"));
                let sum_url = format!("{url}.sha256sum");
                (url, &["deno.exe"], sum_url)
            };
            // Somme publiée à côté de l'archive : vérifiée avant toute extraction.
            let want = only_sha256(&http_get(&sum_url)?.into_string().map_err(|e| e.to_string())?)
                .ok_or_else(|| VERIFY_FAILED.to_string())?;
            let zip_path = dir.join(format!("{component}.zip"));
            download(app, component, &url, &zip_path, Some(&want))?;
            emit("extracting");
            let r = extract(&zip_path, wanted, &dir);
            let _ = std::fs::remove_file(&zip_path);
            r?;
        }
        "app" => update_app(app)?,
        _ => return Err(format!("Composant inconnu : {component}")),
    }
    emit("done");
    Ok(())
}

/// Une installation à la fois : l'affichage peut être rouvert pendant l'une d'elles.
static INSTALLING: Mutex<()> = Mutex::new(());

#[tauri::command]
async fn install_tools(app: AppHandle, mut components: Vec<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _one = INSTALLING.try_lock().unwrap_or_else(|_| {
            let one = INSTALLING.lock().unwrap_or_else(|e| e.into_inner());
            let missing = tool_status().missing; // la précédente a fait le reste
            components.retain(|c| missing.contains(c));
            one
        });
        together(&components, |c| {
            install_one(&app, c).inspect_err(|e| {
                let _ = app.emit(
                    "setup-progress",
                    SetupProgress { component: c.into(), status: "error".into(), downloaded: 0, total: None, message: Some(e.clone()) },
                );
            })
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Installe tout en même temps : le serveur le plus lent ne fait plus attendre les
/// autres. Sauf l'app, après eux, car elle se ferme. Un échec n'arrête pas le reste.
fn together(components: &[String], install: impl Fn(&str) -> Result<(), String> + Sync) -> Result<(), String> {
    let (app, tools): (Vec<_>, Vec<_>) = components.iter().partition(|c| *c == "app");
    let mut results: Vec<_> = std::thread::scope(|s| {
        let started: Vec<_> = tools.iter().map(|c| s.spawn(|| install(c))).collect();
        started.into_iter().map(|t| t.join().unwrap()).collect()
    });
    results.extend(app.iter().map(|c| install(c)));
    let errors: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
}

// ---------------------------------------------------------------------------
// Mises à jour
// ---------------------------------------------------------------------------

const URL_RELEASE: &str = "https://api.github.com/repos/Clyx978/youtubedl-studio/releases/latest";
const URL_YTDLP_RELEASE: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
const SETUP_PREFIX: &str = "https://github.com/Clyx978/youtubedl-studio/releases/download/";

/// Setup d'une version publiée sur GitHub.
#[derive(Debug, PartialEq)]
struct Release {
    version: String,
    url: String,
    sha256: String,
}

fn release_from(v: &Value) -> Option<Release> {
    let version = s(v, "tag_name")?.trim_start_matches('v').to_string();
    let setup = v.get("assets")?.as_array()?.iter().find(|a| {
        s(a, "name").is_some_and(|n| n.contains("Setup") && n.ends_with(".exe"))
            && s(a, "browser_download_url").is_some_and(|u| u.starts_with(SETUP_PREFIX))
    })?;
    Some(Release {
        version,
        url: s(setup, "browser_download_url")?,
        sha256: s(setup, "digest")?.strip_prefix("sha256:")?.to_lowercase(),
    })
}

fn latest_release() -> Result<Release, String> {
    let text = http_get(URL_RELEASE)?.into_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("Réponse illisible : {e}"))?;
    release_from(&v).ok_or_else(|| "La dernière version publiée n'a pas d'installateur.".into())
}

/// « 9.1 », « v2.9.9 » ou « n8.0.1-full_build » -> nombres comparables.
fn numbers(version: &str) -> [u32; 3] {
    let clean = version.trim().trim_start_matches(|c: char| !c.is_ascii_digit());
    let clean = clean.split(['-', '+', ' ']).next().unwrap_or("");
    let mut parts = clean.split('.').map(|x| x.parse().unwrap_or(0));
    [parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0)]
}

#[derive(Serialize)]
struct Updates {
    components: Vec<&'static str>, // à installer, l'app en dernier
    app: Option<String>,           // nouvelle version de l'app
    ytdlp: Option<String>,         // nouvelle version de yt-dlp, si demandée
    errors: Vec<String>,
}

fn latest_ytdlp() -> Result<String, String> {
    let text = http_get(URL_YTDLP_RELEASE)?.into_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("Réponse illisible : {e}"))?;
    s(&v, "tag_name").ok_or_else(|| format!("Réponse illisible ({URL_YTDLP_RELEASE})"))
}

/// Cherche ce qui a une version plus récente, sans rien installer. `with_ytdlp` :
/// yt-dlp aussi, inutile pendant une mise à jour où il s'en charge lui-même.
#[tauri::command]
async fn check_updates(with_ytdlp: bool) -> Result<Updates, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut u = Updates { components: vec![], app: None, ytdlp: None, errors: vec![] };
        if with_ytdlp {
            let current = find_tool("yt-dlp").and_then(|p| version_of(&p, &["--version"], 0));
            match latest_ytdlp() {
                Ok(v) if current.is_some_and(|c| numbers(&c) < numbers(&v)) => u.ytdlp = Some(v),
                Ok(_) => {}
                Err(e) => u.errors.push(e),
            }
        }
        let latest = |url: &str| -> Result<[u32; 3], String> {
            let v = numbers(&http_get(url)?.into_string().map_err(|e| e.to_string())?);
            if v == [0; 3] { Err(format!("Réponse illisible ({url})")) } else { Ok(v) }
        };
        let ffmpeg = find_tool("ffmpeg").and_then(|p| version_of(&p, &["-hide_banner", "-version"], 2));
        match latest(URL_FFMPEG_VERSION) {
            // Celui du PC n'est jamais modifié : l'app prend sa propre copie.
            Ok(v) if ffmpeg.is_none_or(|f| numbers(&f) < v) => u.components.push("ffmpeg"),
            Ok(_) => {}
            Err(e) => u.errors.push(e),
        }
        // Node et un Deno installés sur le PC conviennent tant qu'ils sont assez récents.
        let deno = tools_dir().join("deno.exe");
        if deno.is_file() {
            match latest(URL_DENO_VERSION) {
                Ok(v) if version_of(&deno, &["--version"], 1).is_none_or(|d| numbers(&d) < v) => u.components.push("deno"),
                Ok(_) => {}
                Err(e) => u.errors.push(e),
            }
        }
        match latest_release() {
            Ok(r) if numbers(&r.version) > numbers(env!("CARGO_PKG_VERSION")) => {
                u.components.push("app");
                u.app = Some(r.version);
            }
            Ok(_) => {}
            Err(e) => u.errors.push(e),
        }
        u
    })
    .await
    .map_err(|e| e.to_string())
}

/// Télécharge le Setup publié, le vérifie, le lance et ferme l'app. Le Setup
/// remplace l'app sur place puis la relance.
fn update_app(app: &AppHandle) -> Result<(), String> {
    let release = latest_release()?;
    // Pas dans `tmp`, vidé au prochain lancement alors que le Setup tourne encore.
    let dir = data_dir().join("update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let setup = dir.join("YoutubeDL-Studio-Setup.exe");
    // Même garantie que pour les outils : installeur vérifié par son sha256 (digest GitHub).
    if let Err(e) = download(app, "app", &release.url, &setup, Some(&release.sha256)) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    let state = app.state::<Downloads>();
    {
        let map = state.map.lock().unwrap();
        if !map.is_empty() {
            return Err("Attendez la fin des téléchargements pour mettre à jour l'app.".into());
        }
        state.closing.store(true, Ordering::Relaxed);
    }
    // Par l'explorateur : lancé par l'app, le Setup s'arrêterait avec elle.
    let mut explorer = explore(&setup.to_string_lossy(), false).inspect_err(|_| state.closing.store(false, Ordering::Relaxed))?;
    let app = app.clone();
    std::thread::spawn(move || {
        // Lui aussi s'arrête avec l'app : sur un PC lent, attendre qu'il ait transmis.
        for _ in 0..300 {
            if !matches!(explorer.try_wait(), Ok(None)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        std::thread::sleep(std::time::Duration::from_millis(1500));
        quit(&app);
    });
    Ok(())
}

#[tauri::command]
async fn update_ytdlp(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _one = INSTALLING.lock().unwrap_or_else(|e| e.into_inner());
        let result = update_found_ytdlp();
        // Celui du PC ne peut pas toujours suivre (Python trop ancien, dossier protégé) :
        // l'app prend alors sa propre copie, qui passe avant.
        let current = find_tool("yt-dlp").and_then(|p| version_of(&p, &["--version"], 0));
        match latest_ytdlp() {
            Ok(v) if current.is_none_or(|c| numbers(&c) < numbers(&v)) => {
                install_one(&app, "ytdlp")?;
                let own = tools_dir().join("yt-dlp.exe");
                if version_of(&own, &["--version"], 0).is_none() {
                    // Bloquée par un antivirus, elle cacherait celui du PC, qui marche.
                    let _ = std::fs::remove_file(own);
                    return Err("yt-dlp : installé, mais ne se lance pas. Un antivirus l'a peut-être bloqué : autorisez YoutubeDL Studio, puis réessayez.".into());
                }
                Ok(format!("Updated yt-dlp to {v}"))
            }
            _ => result,
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Met à jour le yt-dlp trouvé, là où il est.
fn update_found_ytdlp() -> Result<String, String> {
    let temp = TempDir::new();
    let out = in_temp(command(ytdlp_path()), &temp).args(["--ignore-config", "-U"]).output().map_err(|e| e.to_string())?;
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
        // Python prendrait un « pip.py » du dossier courant, celui d'où l'app a été ouverte.
        let out = command(py)
            .current_dir(data_dir())
            .args(["-m", "pip", "install", "-U", "yt-dlp[default]"])
            .output()
            .map_err(|e| e.to_string())?;
        text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        return if out.status.success() { Ok(text) } else { Err(text) };
    }
    if out.status.success() { Ok(text) } else { Err(text) }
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
    /// Position dans une page qui contient plusieurs vidéos : elles ont toutes son adresse.
    item: Option<usize>,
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
    formats: Vec<Format>,
    entries: Vec<Entry>,
}

/// Ce qu'il faut d'un format pour estimer la taille (voir ui/size.js).
#[derive(Serialize)]
struct Format {
    vcodec: Option<String>,
    acodec: Option<String>,
    res: Option<f64>,  // petit côté
    long: Option<f64>, // grand côté
    fps: Option<f64>,
    preference: Option<f64>,
    size: Option<f64>,
    tbr: Option<f64>,
}

/// Dans l'ordre de yt-dlp : du moins bon au meilleur.
fn formats_from(v: &Value) -> Vec<Format> {
    let list = v.get("formats").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    list.iter()
        .map(|f| {
            let n = |k: &str| f.get(k).and_then(Value::as_f64);
            let sides = || [n("width"), n("height")].into_iter().flatten().filter(|x| *x > 0.0);
            Format {
                vcodec: s(f, "vcodec"),
                acodec: s(f, "acodec"),
                res: sides().reduce(f64::min),
                long: sides().reduce(f64::max),
                fps: n("fps"),
                preference: n("preference"),
                size: n("filesize").or_else(|| n("filesize_approx")),
                tbr: n("tbr"),
            }
        })
        // Les planches de vignettes n'ont ni image ni son.
        .filter(|f| f.vcodec.as_deref() != Some("none") || f.acodec.as_deref() != Some("none"))
        .collect()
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
    let is_yt = s(v, "ie_key").is_some_and(|k| k == "Youtube"); // et pas « YoutubeTab », une playlist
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
        item: None,
    })
}

/// Résolution comme YouTube la nomme : 1080 pour un Short de 1080×1920 ou un film
/// de 1920×804.
fn resolution(width: f64, height: f64) -> u32 {
    let (long, short) = (width.max(height), width.min(height));
    short.max(long * 9.0 / 16.0).round() as u32
}

/// Aplati les playlists imbriquées (ex. onglets d'une chaîne).
fn collect_entries(v: &Value, out: &mut Vec<Entry>) {
    if let Some(list) = v.get("entries").and_then(Value::as_array) {
        let page = s(v, "webpage_url");
        for (i, e) in list.iter().enumerate() {
            if e.get("entries").is_some() {
                collect_entries(e, out);
            } else if let Some(mut en) = entry_from(e) {
                en.item = (page.as_ref() == Some(&en.url)).then_some(i + 1);
                out.push(en);
            }
        }
    }
}

/// Réponse de yt-dlp. Un site coupe parfois un titre au milieu d'un emoji : la moitié qui reste
/// (« \ud83d » seul) rendrait toute la liste illisible. Elle est retirée.
fn read_json(text: &[u8]) -> serde_json::Result<Value> {
    serde_json::from_slice(text).or_else(|_| serde_json::from_slice(&without_halves(text)))
}

fn without_halves(text: &[u8]) -> Vec<u8> {
    let half = |i: usize| {
        let code = text.get(i..i + 6)?.strip_prefix(b"\\u")?;
        u16::from_str_radix(std::str::from_utf8(code).ok()?, 16).ok().filter(|c| (0xD800..0xE000).contains(c))
    };
    let (mut out, mut i) = (Vec::with_capacity(text.len()), 0);
    while i < text.len() {
        let (keep, next) = match (half(i), half(i + 6)) {
            (Some(a), Some(b)) if a < 0xDC00 && b >= 0xDC00 => (12, 12), // un emoji entier
            (Some(_), _) => (0, 6),
            _ if text[i] == b'\\' => (2, 2), // « \\ud83d » : une vraie barre, suivie de lettres
            _ => (1, 1),
        };
        out.extend_from_slice(&text[i..text.len().min(i + keep)]);
        i += next;
    }
    out
}

const LIVE: &str = "Ce direct est en cours : il pourra être téléchargé une fois terminé.";

/// Début du message affiché quand yt-dlp.exe lui-même a planté.
const CRASH: &str = "[PYI-";

const FROZEN: &str = "yt-dlp démarre mais reste figé, avant même de contacter le site. Redémarrez l'ordinateur, puis réessayez. Si cela continue, autorisez YoutubeDL Studio dans votre antivirus.";
const SILENT: &str = "Le site ne répond plus depuis deux minutes. Vérifiez votre connexion et coupez votre VPN si vous en avez un, puis réessayez.";

/// La raison d'un échec : la dernière erreur de yt-dlp, la plus utile, sinon la
/// dernière ligne. Celle d'un plantage n'explique rien : la précédente, oui.
fn reason(errors: &[String]) -> Option<String> {
    let last = |f: &dyn Fn(&str) -> bool| errors.iter().map(|l| l.trim()).rev().find(|l| !l.is_empty() && f(l));
    last(&|l| l.starts_with("ERROR"))
        .or_else(|| last(&|l| !l.starts_with(CRASH)))
        .or_else(|| last(&|_| true))
        .map(|l| l.replace("ERROR: ", "").trim().to_string())
}

// ---------------------------------------------------------------------------
// Portée réseau : session et affinage automatique (anti-SSRF)
// ---------------------------------------------------------------------------
// La session (cookies YouTube) ne part que vers YouTube/Google. L'affinage
// AUTOMATIQUE de la taille d'une playlist analyse quelques entrées ; on le limite
// au même site que la playlist et jamais vers une adresse non routable, pour
// qu'un flux hostile (RSS/M3U) ne fasse pas contacter le LAN, localhost ou les
// métadonnées cloud. Une analyse/un téléchargement voulus par l'utilisateur (lien
// collé, « Tout charger », clic) ne sont pas limités ici : seul l'éventail auto l'est.

/// Sites YouTube/Google : les seuls vers qui joindre la session de l'app.
const GOOGLE_SITES: [&str; 7] =
    ["youtube.com", "youtu.be", "youtube-nocookie.com", "googlevideo.com", "ytimg.com", "ggpht.com", "google.com"];

/// `host` vaut-il `suffix`, ou en est-il un sous-domaine ?
fn host_in(host: &str, suffix: &str) -> bool {
    host == suffix || host.strip_suffix(suffix).is_some_and(|p| p.ends_with('.'))
}

fn is_google_host(host: &str) -> bool {
    GOOGLE_SITES.iter().any(|s| host_in(host, s))
}

/// Hôte réseau d'une URL (minuscule, sans port ni point final), seulement s'il est
/// syntaxiquement propre. None pour une recherche `ytsearch:`, un identifiant, ou
/// tout ce qui n'est pas une URL réseau — et pour un hôte douteux (barre inverse,
/// « @ »…) qu'un analyseur pourrait lire autrement que yt-dlp : on refuse alors.
fn url_host(url: &str) -> Option<String> {
    let after = url.trim().split_once("://")?.1;
    let authority = after.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(""); // retire « user:pass@ »
    let host = match host_port.strip_prefix('[') {
        Some(v6) => v6.split(']').next()?, // littéral IPv6 [..]
        None => host_port.split(':').next().unwrap_or(""),
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let clean = !host.is_empty()
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'));
    clean.then_some(host)
}

/// La cible est-elle YouTube/Google (ou une recherche yt-dlp, par nature YouTube) ?
/// Décide si la session de l'app peut être jointe.
fn is_youtube_target(url: &str) -> bool {
    match url_host(url) {
        Some(h) => is_google_host(&h),
        None => !url.contains("://"), // ytsearch:…, mots : YouTube
    }
}

/// `entry` est-il du même site que `origin` (même hôte, sous-domaine de l'autre, ou
/// tous deux chez YouTube/Google) ? Limite l'affinage aux vraies entrées d'une
/// playlist, pas aux URL arbitraires qu'un flux hostile y glisse.
fn same_site(entry: &str, origin: &str) -> bool {
    match (url_host(entry), url_host(origin)) {
        (Some(e), Some(o)) => {
            (is_google_host(&e) && is_google_host(&o)) || e == o || host_in(&e, &o) || host_in(&o, &e)
        }
        _ => false,
    }
}

/// Adresse qu'un affinage automatique ne doit jamais contacter : boucle locale,
/// réseau privé, lien-local (169.254.169.254 = métadonnées cloud), etc.
fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            a.is_loopback() || a.is_private() || a.is_link_local() || a.is_broadcast()
                || a.is_documentation() || a.is_unspecified() || a.is_multicast()
                || o[0] == 0                                   // 0.0.0.0/8
                || (o[0] == 100 && (64..128).contains(&o[1]))  // 100.64/10 (CGNAT)
                || (o[0] == 198 && (o[1] & 0xfe) == 18)        // 198.18/15 (bancs d'essai)
                || o[0] >= 240                                 // 240/4 (réservé/diffusion)
        }
        IpAddr::V6(a) => {
            a.is_loopback() || a.is_unspecified() || a.is_multicast()
                || (a.segments()[0] & 0xfe00) == 0xfc00 // fc00::/7 (local unique)
                || (a.segments()[0] & 0xffc0) == 0xfe80 // fe80::/10 (lien-local)
                || a.to_ipv4_mapped().is_some_and(|v4| is_blocked_ip(IpAddr::V4(v4)))
        }
    }
}

/// L'hôte de `url` mène-t-il (ou pourrait-il mener) à une adresse non routable ?
/// Prudent : hôte absent ou irrésoluble = bloqué (on n'affine pas plutôt que de risquer).
fn resolves_to_blocked(url: &str) -> bool {
    let Some(host) = url_host(url) else { return true };
    if let Ok(ip) = host.parse::<IpAddr>() {
        return is_blocked_ip(ip);
    }
    match (host.as_str(), 0u16).to_socket_addrs() {
        Ok(addrs) => {
            let mut seen = false;
            for a in addrs {
                seen = true;
                if is_blocked_ip(a.ip()) {
                    return true;
                }
            }
            !seen // aucune adresse résolue
        }
        Err(_) => true,
    }
}

#[tauri::command]
async fn analyze(app: AppHandle, url: String, cookies_browser: Option<String>, first: Option<u32>, refine_of: Option<String>) -> Result<MediaInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // Affinage automatique (entrée d'une playlist) : n'analyser qu'une vraie
        // entrée du même site, jamais une adresse locale/non routable. `refine_of`
        // = None quand l'utilisateur agit lui-même (pas de limite ici).
        if let Some(origin) = &refine_of {
            if !same_site(&url, origin) {
                return Err("Entrée ignorée : autre site que la playlist.".to_string());
            }
            if !url_host(&url).as_deref().is_some_and(is_google_host) && resolves_to_blocked(&url) {
                return Err("Entrée ignorée : adresse locale ou non routable.".to_string());
            }
        }
        // La session (cookies de l'app) ne part que vers YouTube/Google.
        let requested = cookies_browser.as_deref().unwrap_or("");
        let source = if is_youtube_target(&url) { requested } else { "" };
        let session = session::resolve(&app, source)?;
        let run = || {
            let temp = TempDir::new();
            let mut c = ytdlp(&temp);
            // `--no-quiet` : une ligne à chaque étape, signe qu'il avance.
            c.args(["-J", "--no-quiet", "--flat-playlist", "--no-warnings"]).args(&session.args);
            // Une grande chaîne demande près d'une minute : l'interface propose la suite.
            if let Some(n) = first {
                c.args(["-I", &format!(":{n}")]);
            }
            c.arg("--").arg(url.trim());
            let secs = std::time::Duration::from_secs;
            watched(c, secs(45), secs(120)).map_err(|e| format!("Impossible de lancer yt-dlp : {e}"))
        };
        // Figé dès le départ : un antivirus a pu le retenir le temps de l'examiner.
        let run = || match run()? {
            Err(true) => run(),
            other => Ok(other),
        };
        let run = || run()?.map_err(|start| if start { FROZEN } else { SILENT }.to_string());
        let mut out = run()?;
        // yt-dlp.exe plante parfois au démarrage, sans rapport avec le lien.
        if !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(CRASH) {
            out = run()?;
        }
        if !out.status.success() {
            let err: Vec<String> = String::from_utf8_lossy(&out.stderr).lines().map(str::to_string).collect();
            return Err(reason(&err).unwrap_or_else(|| "Erreur inconnue".into()));
        }
        // Le résultat est la dernière ligne, après celles des étapes.
        let json = out.stdout.trim_ascii_end().rsplit(|b| *b == b'\n').next().unwrap_or_default();
        let v = read_json(json).map_err(|e| format!("Réponse illisible : {e}"))?;
        if v.get("is_live").and_then(Value::as_bool) == Some(true) {
            return Err(LIVE.into());
        }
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
                formats: vec![],
                entries,
            })
        } else {
            let mut heights: Vec<u32> = v
                .get("formats")
                .and_then(Value::as_array)
                .map(|fs| {
                    fs.iter()
                        .filter(|f| f.get("vcodec").and_then(Value::as_str) != Some("none"))
                        .filter_map(|f| {
                            let h = f.get("height").and_then(Value::as_f64)?;
                            Some(resolution(f.get("width").and_then(Value::as_f64).unwrap_or(h), h))
                        })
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
                formats: formats_from(&v),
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
    item: Option<u32>,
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
    /// Playlist prise d'un bloc et arrêtée en route : ses vidéos déjà rangées, « site numéro|fichier » par ligne.
    #[serde(default)]
    placed: String,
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
    stage: Option<String>,
    file: Option<String>,
    resolution: Option<String>, // réellement obtenue, ex. « 1080p60 »
    message: Option<String>,
    placed: Option<String>, // à redonner dans la demande si elle est refaite
}

struct Running {
    pid: u32,
    cancelled: bool,
    group: Option<win32job::Job>, // yt-dlp et tout ce qu'il lance ; le fermer les arrête
}

impl Running {
    fn stop(&mut self) {
        self.cancelled = true;
        self.halt();
    }

    /// `taskkill` seul raterait un processus né pendant qu'il fait sa liste, ce qui
    /// arrive au démarrage de yt-dlp.exe : il continuerait sans que rien ne l'arrête.
    fn halt(&mut self) {
        self.group = None;
        kill(self.pid);
    }
}

fn group_with(child: &Child) -> Result<win32job::Job, win32job::JobError> {
    use std::os::windows::io::AsRawHandle;
    let group = win32job::Job::create()?;
    let mut info = group.query_extended_limit_info()?;
    info.limit_kill_on_job_close();
    group.set_extended_limit_info(&info)?;
    group.assign_process(child.as_raw_handle() as isize)?;
    Ok(group)
}

#[derive(Default)]
struct Downloads {
    map: Arc<Mutex<HashMap<String, Running>>>,
    asking: Arc<AtomicBool>,  // question « quitter ? » affichée
    closing: Arc<AtomicBool>, // l'app se ferme : ne plus rien lancer
    partial: Arc<Mutex<HashMap<String, WorkDir>>>, // coupés en route : « Réessayer » les reprend
    done: Mutex<Vec<String>>, // terminés depuis l'ouverture
}

fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c })
        .collect();
    // Windows retire l'espace ou le point final d'un nom de dossier : couper d'abord.
    let t: String = cleaned.trim().chars().take(120).collect();
    let t = t.trim_end_matches([' ', '.']);
    if t.is_empty() {
        return "Playlist".into();
    }
    // Noms réservés par Windows, même suivis d'une extension.
    let base = t.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let numbered = |p: &str| base.strip_prefix(p).is_some_and(|n| n.len() == 1 && n != "0" && n.chars().all(|c| c.is_ascii_digit()));
    if ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str()) || numbered("COM") || numbered("LPT") {
        return format!("_{t}");
    }
    t.into()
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

/// « res » ne regarde que le petit côté : un film très large en 1440p (2560×1072)
/// passerait pour du 1080p. On limite donc aussi le grand côté, avec de la marge
/// pour les téléphones en 1080×2400 (voir `fits` dans ui/size.js). À défaut, comme avant.
fn video_formats(j: &JobRequest) -> String {
    match j.quality.parse::<u32>() {
        Ok(h) => {
            let max = format!("[width<=?{0}][height<=?{0}]", h * 9 / 4);
            format!("bv*{max}+ba/b{max}/bv*+ba/b")
        }
        Err(_) => "bv*+ba/b".into(),
    }
}

/// Longueur laissée au titre : Windows limite un nom à 255 caractères et, souvent, le
/// chemin entier à 259. Il reste à loger le dossier de travail (ou de la playlist), les
/// numéros et la fin des fichiers temporaires (« .f616.mp4.part-Frag1234.part »).
fn title_length(j: &JobRequest, extra: usize) -> usize {
    let count = |x: &str| x.encode_utf16().count();
    let playlist = j.subfolder.as_deref().map_or(0, |x| count(&sanitize(x)) + 1);
    let work = 12 + 28; // « .ydl-1234567 » et « /00001-format/ », format coupé à 20
    let used = count(j.dest.trim_end_matches('\\')) + 1 + (work + 28).max(playlist + 10) + 6 + extra;
    259usize.saturating_sub(used).clamp(20, 255 - 28 - 6 - extra)
}

/// Dans le dossier de travail : les vidéos que yt-dlp doit sauter, « site numéro » par ligne.
const ARCHIVE: &str = "placed";

/// Le fichier d'une ligne de `placed`. (Un chemin ne contient jamais de « | ».)
fn placed_file(line: &str) -> PathBuf {
    line.rsplit_once('|').map(|(_, f)| f.into()).unwrap_or_default()
}

fn placed_line(video: &Value, file: &Path) -> Option<String> {
    // Sur un site inconnu de yt-dlp, un même numéro sert parfois à toutes les vidéos de la page.
    let site = s(video, "extractor_key").filter(|x| x != "Generic")?;
    // Un numéro sur deux lignes en ajouterait une fausse.
    let number = s(video, "id").filter(|x| !x.contains(char::is_control))?;
    Some(format!("{} {number}|{}", site.to_lowercase(), file.display()))
}

/// Début des lignes demandées à yt-dlp, impossible à deviner : un site choisit des textes que
/// yt-dlp affiche aussi (numéro de la vidéo, erreur…), et pourrait sinon imiter ces lignes.
fn marker() -> String {
    use std::hash::BuildHasher;
    format!("{:016x}", std::collections::hash_map::RandomState::new().hash_one(0))
}

fn build_args(j: &JobRequest, mark: &str) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    let mut push = |xs: &[&str]| a.extend(xs.iter().map(|x| x.to_string()));

    push(&["--no-playlist", "--newline", "--progress", "--no-colors", "--no-simulate"]);
    // Une miniature ou un sous-titre en échec ne doit pas faire perdre la vidéo.
    push(&["--ignore-errors"]);
    // Par défaut, yt-dlp saute sans rien dire un morceau introuvable : vidéo trouée.
    push(&["--abort-on-unavailable-fragments"]);
    // Sans pause, yt-dlp épuise ses 10 essais en une seconde : la moindre coupure
    // du Wi-Fi ferait perdre le téléchargement. Ainsi, il attend environ deux minutes.
    push(&["--retry-sleep", "http:exp=1:20", "--retry-sleep", "fragment:exp=1:20"]);
    push(&["--extractor-retries", "4", "--retry-sleep", "extractor:3"]);
    // Un direct ne finit pas : il occuperait la file sans jamais donner de vidéo.
    push(&["--match-filters", "!is_live", "--print", &format!("pre_process:{mark}LIVE|%(is_live)s")]);
    push(&[
        "--progress-template",
        &format!("download:{mark}PROG|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(info.format_id)s|%(progress.filename)s"),
        "--progress-template",
        &format!("postprocess:{mark}PP|%(progress.status)s|%(progress.postprocessor)s"),
        "--print",
        &format!("after_move:{mark}LIST|%(n_entries|0)s|%(playlist_webpage_url,playlist_id|)s"),
        "--print",
        &format!("after_move:{mark}FILE|%(.{{extractor_key,id,filepath}})j"),
        "--print",
        &format!("after_move:{mark}RES|%(width)s|%(height)s|%(fps)s"),
    ]);
    // Un demi-emoji ferait échouer la fusion, qui ne retrouverait pas le fichier (voir `read_json`).
    push(&["--replace-in-metadata", "title,uploader", r"[\ud800-\udfff]", ""]);
    if !j.placed.is_empty() {
        push(&["--download-archive", ARCHIVE]);
    }

    // Nom de fichier. Windows le limite à 255 caractères, et certains sites donnent
    // toute la légende comme titre (YouTube s'arrête à 100).
    // Chaîne ou date inconnue : rien, plutôt que « NA - ».
    let (before, after, extra) = match j.template.as_str() {
        "title_id" => ("", " [%(id)s]", 14),
        "channel_title" => ("%(uploader|).60s%(uploader& - |)s", "", 63),
        "date_title" => ("%(upload_date>%Y-%m-%d|)s%(upload_date& - |)s", "", 13),
        _ => ("", "", 0),
    };
    // Windows compte un emoji pour deux caractères, yt-dlp pour un seul : couper le titre comme Windows.
    let (room, emoji) = (title_length(j, extra), r"\U00010000-\U0010ffff");
    push(&["--parse-metadata", &format!("title:(?P<short>(?:[{emoji}]|[^{emoji}]{{1,2}}){{0,{}}}[^{emoji}]{{0,{}}})", room / 2, room % 2)]);
    let name = format!("{before}%(short,title).{}s{after}", room.min(120));
    // Un dossier par vidéo : deux du même titre s'écraseraient. Et par format : une
    // reprise ne doit jamais continuer le fichier d'un autre format.
    let mut out = String::from("%(autonumber)s-%(format_id).20s/");
    if let Some(i) = j.index {
        out.push_str(&format!("{i:03} - "));
    }
    out.push_str(&name);
    out.push_str(".%(ext)s");
    // Chemin relatif : yt-dlp tourne dans le dossier de travail. Il remplacerait
    // les « ~ » et « $nom » d'un dossier donné ici.
    push(&["-o", &out]);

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
        push(&["-f", &video_formats(j)]);
        push(&["-S", &video_sort(j)]);
        // WEBM refuse H.264 et AAC : MKV en secours. (Pas pour MP4 : yt-dlp y
        // préférerait MKV pour du VP9 ou de l'AV1, que MP4 accepte très bien.)
        let merge = if j.container == "webm" { "webm/mkv" } else { j.container.as_str() };
        push(&["--merge-output-format", merge]);
        if j.container == "mkv" {
            // Aussi quand le site ne donne qu'un seul fichier, sans fusion.
            push(&["--remux-video", "mkv"]);
        } else if j.embed_thumbnail && j.container == "mp4" {
            // Un WEBM ne peut pas contenir de miniature.
            push(&["--remux-video", "webm>mkv"]);
        }
        if j.embed_thumbnail && j.container != "webm" {
            push(&["--embed-thumbnail"]);
        }
        if j.embed_thumbnail && j.container == "mkv" && !(j.section_start.trim().is_empty() && j.section_end.trim().is_empty()) {
            // Une miniature WebP dans un MKV serait perdue en coupant l'extrait.
            push(&["--convert-thumbnails", "png"]);
        }
        if j.subtitles {
            let langs = if j.sub_langs.trim().is_empty() { "fr,en" } else { j.sub_langs.trim() };
            push(&["--write-subs", "--write-auto-subs", "--sub-langs", langs, "--embed-subs"]);
            // Pas de fichiers .vtt à côté de la vidéo.
            push(&["--compat-options", "no-keep-subs"]);
            push(&["--print", &format!("after_move:{mark}SUBS|%(requested_subtitles)j")]);
        }
    }

    if j.embed_metadata {
        push(&["--embed-metadata"]);
    }
    // `--embed-metadata` ajoute les chapitres d'office : le refus doit être explicite.
    push(&[if j.embed_chapters { "--embed-chapters" } else { "--no-embed-chapters" }]);
    // Couper les sponsors décalerait les temps demandés pour un extrait.
    if j.sponsorblock && j.section_start.trim().is_empty() && j.section_end.trim().is_empty() {
        push(&["--sponsorblock-remove", "sponsor,selfpromo,interaction"]);
        if j.mode == "audio" && j.audio_format == "flac" {
            // Simplement copié, un FLAC coupé garde la durée d'origine.
            push(&["--ppa", "ModifyChapters+ffmpeg_o:-c:a flac"]);
        }
    }
    if !j.rate_limit.trim().is_empty() {
        push(&["-r", j.rate_limit.trim()]);
    }
    // La limite de vitesse vaut pour chaque fragment : à quatre, elle serait quadruplée.
    if j.fragments > 1 && j.rate_limit.trim().is_empty() {
        push(&["-N", &j.fragments.to_string()]);
    }
    push(&[if j.keep_mtime { "--mtime" } else { "--no-mtime" }]);
    if let Some(i) = j.item {
        push(&["--playlist-items", &i.to_string()]);
    }
    push(&["--", &j.url]);
    a
}

/// Dossier de travail d'un téléchargement, effacé quoi qu'il arrive. Travailler à
/// part évite de reprendre, d'écraser ou de supprimer un fichier déjà présent qui
/// porte le même titre. Il est dans la destination pour finir par un renommage.
struct WorkDir {
    path: PathBuf,
    record: PathBuf,
    sizes: HashMap<String, f64>, // taille exacte de chaque fichier sur le site
}

const WORK_PREFIX: &str = ".ydl-";

fn records_dir() -> PathBuf {
    data_dir().join("work")
}

impl WorkDir {
    /// `probe` : les vidéos iront dans `dest` même, et pas dans un sous-dossier.
    fn new(dest: &Path, id: &str, probe: bool) -> Result<WorkDir, String> {
        let failed = |e: std::io::Error| format!("Impossible d'écrire dans {} : {e}", dest.display());
        std::fs::create_dir_all(dest).map_err(failed)?;
        // Court : Windows limite souvent un chemin à 260 caractères. Et toujours nouveau :
        // celui d'un essai précédent peut contenir une vidéo gardée (voir `keep`).
        let short: String = sanitize(id).chars().take(6).collect();
        let mut n = 1;
        let name = loop {
            let name = if n == 1 { format!("{WORK_PREFIX}{short}") } else { format!("{WORK_PREFIX}{short}-{n}") };
            match std::fs::create_dir(dest.join(&name)) {
                Ok(()) => break name,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1000 => n += 1,
                Err(e) => return Err(failed(e)),
            }
        };
        let w = WorkDir { path: dest.join(&name), record: records_dir().join(&name), sizes: HashMap::new() };
        // Noté ailleurs pour le nettoyer au prochain lancement après un arrêt brutal.
        let _ = std::fs::create_dir_all(records_dir());
        let _ = std::fs::write(&w.record, w.path.to_string_lossy().as_bytes());
        // « C:\ » accepte les dossiers mais pas les fichiers : le savoir avant de télécharger.
        if probe {
            let probe = dest.join(format!("{name}.tmp"));
            std::fs::File::create(&probe).map_err(failed)?;
            let _ = std::fs::remove_file(probe);
        }
        Ok(w)
    }

    /// Vrai si le site a changé ce fichier depuis l'essai précédent : le continuer collerait
    /// deux versions. YouTube ajoute ou retire parfois quelques octets, sans importance.
    fn changed(&mut self, file: &str, size: f64) -> bool {
        self.sizes.insert(file.into(), size).is_some_and(|before| (before - size).abs() > 100.0)
    }

    /// Efface ce qui était commencé. Faux s'il en reste.
    fn restart(&mut self) -> bool {
        self.sizes.clear();
        std::fs::read_dir(&self.path).into_iter().flatten().flatten().map(|f| f.path()).filter(|d| d.is_dir()).all(|d| remove_dir(&d))
    }

    /// Laisse le dossier en place, maintenant et au prochain lancement.
    fn keep(self) {
        let _ = std::fs::remove_file(&self.record);
        std::mem::forget(self);
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        // Clé USB retirée : garder la note, pour nettoyer quand elle reviendra.
        let unplugged = self.path.ancestors().last().is_some_and(|root| !root.exists());
        if !unplugged && remove_dir(&self.path) {
            let _ = std::fs::remove_file(&self.record);
        }
    }
}

/// Coupé pendant qu'il prenait plusieurs morceaux à la fois (HLS, DASH), yt-dlp note parfois
/// un numéro trop grand dans son fichier .ytdl : reprendre sauterait des morceaux sans le dire.
/// Sans le .part, il refait ce flux du début. Faux si l'un d'eux n'a pas pu être effacé.
fn restart_unsure(work: &Path) -> bool {
    let list = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path()).collect::<Vec<_>>();
    list(work).iter().flat_map(|d| list(d)).filter(|f| f.extension().is_some_and(|e| e == "ytdl")).all(|f| {
        let part = f.with_extension("part");
        !part.exists() || std::fs::remove_file(part).is_ok()
    })
}

/// Efface les dossiers de travail laissés par un arrêt brutal. La liste est relevée
/// tout de suite, sans ceux des téléchargements à venir ; le reste en arrière-plan,
/// car un disque réseau absent fait attendre 40 s.
fn clean_work_dirs() {
    let records: Vec<_> = std::fs::read_dir(records_dir()).into_iter().flatten().flatten().collect();
    std::thread::spawn(move || clean_records(records));
}

fn clean_records(records: Vec<std::fs::DirEntry>) {
    for record in records {
        let Ok(path) = std::fs::read_to_string(record.path()).map(PathBuf::from) else { continue };
        let ours = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with(WORK_PREFIX));
        if ours && path.ancestors().last().is_some_and(|root| !root.exists()) {
            continue; // clé USB débranchée : une prochaine fois
        }
        if ours && path.is_dir() && std::fs::remove_dir_all(&path).is_err() {
            continue; // réessaie au prochain lancement
        }
        let _ = std::fs::remove_file(record.path());
    }
}

/// yt-dlp ne peut pas annoncer un titre coupé au milieu d'un emoji : le nom annoncé
/// n'a pas ce demi-caractère, le vrai fichier si. Lui donne le nom annoncé.
fn recover_name(file: &Path) {
    let (Some(dir), Some(name)) = (file.parent(), file.file_name()) else { return };
    if file.exists() {
        return;
    }
    let same = |f: &std::fs::DirEntry| f.file_name().to_string_lossy().replace('\u{FFFD}', "") == name.to_string_lossy().replace('\u{FFFD}', "");
    if let Some(found) = std::fs::read_dir(dir).into_iter().flatten().flatten().find(same) {
        let _ = std::fs::rename(found.path(), file);
    }
}

/// Le fichier annoncé par yt-dlp : « dossier/nom » dans le dossier de travail (voir `-o`). Seuls ces deux
/// noms comptent, pour ne jamais prendre un fichier d'ailleurs, ni même contacter un PC du réseau.
fn work_file(work: &Path, announced: &str) -> Option<PathBuf> {
    use std::path::Component::Normal;
    let mut names = Path::new(announced).components().rev().map_while(|c| match c {
        Normal(n) if !n.to_string_lossy().contains(':') => Some(n),
        _ => None,
    });
    let (name, dir) = (names.next()?, names.next()?);
    let dir = work.join(dir);
    let file = dir.join(name);
    // Un vrai dossier et un vrai fichier : un lien mènerait ailleurs.
    std::fs::symlink_metadata(&dir).ok().filter(|m| m.is_dir())?;
    recover_name(&file);
    std::fs::symlink_metadata(&file).ok().filter(|m| m.is_file())?;
    Some(file)
}

/// Range un fichier terminé dans `dir` sous un nom libre : « Titre.mp4 », sinon
/// « Titre (2).mp4 »… N'écrase jamais rien.
fn place(src: &Path, dir: &Path, stem: &str) -> Result<PathBuf, String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::create_dir_all(dir).map_err(|e| format!("Impossible de créer {} : {e}", dir.display()))?;
    let ext = src.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let target = (1..)
        .map(|n| match n {
            1 => dir.join(format!("{stem}{ext}")),
            n => dir.join(format!("{stem} ({n}){ext}")),
        })
        .find(|p| !p.exists())
        .unwrap();
    // Un antivirus peut tenir le fichier quelques instants.
    let mut tries = 0;
    while let Err(e) = std::fs::rename(src, &target) {
        tries += 1;
        if tries > 10 {
            return Err(format!("Impossible d'enregistrer {} : {e}", target.display()));
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    Ok(target)
}

/// Sous-titres demandés mais absents : yt-dlp ne le dit que par un avertissement.
fn missing_subs(found: &str) -> Option<&'static str> {
    match serde_json::from_str::<Value>(found) {
        // Une langue absente alors qu'une autre existe est normale. Sans fichier : refusée.
        Ok(Value::Object(o)) if !o.is_empty() => {
            o.values().any(|x| x.get("filepath").is_none()).then_some("Le site a refusé des sous-titres : réessayez plus tard si vous en avez besoin.")
        }
        _ => Some("Pas de sous-titres dans les langues demandées."),
    }
}

fn num(x: &str) -> Option<f64> {
    x.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Étapes de yt-dlp qui passent avant le téléchargement : ce n'est pas encore le traitement final.
const BEFORE: [&str; 3] = ["MetadataParser", "SponsorBlock", "ThumbnailsConvertor"];

fn pp_label(pp: &str) -> String {
    match pp {
        "Merger" => "Fusion audio + vidéo",
        "ExtractAudio" => "Conversion audio",
        "EmbedThumbnail" => "Ajout de la miniature",
        "FFmpegMetadata" | "Metadata" => "Ajout des métadonnées",
        "EmbedSubtitle" => "Ajout des sous-titres",
        "ModifyChapters" => "Suppression des sponsors",
        "MoveFiles" => "Finalisation",
        _ => "Traitement",
    }
    .to_string()
}

#[tauri::command]
async fn start_download(app: AppHandle, state: State<'_, Downloads>, job: JobRequest) -> Result<(), String> {
    let id = job.id.clone();
    {
        // Inscrit dès la préparation : fermer l'app pendant celle-ci pose la question.
        // Même verrou que la fermeture : rien ne démarre après elle.
        let mut m = state.map.lock().unwrap();
        if state.closing.load(Ordering::Relaxed) {
            return Err("L'app se ferme.".into());
        }
        m.insert(id.clone(), Running { pid: 0, cancelled: false, group: None });
    }
    let started = prepare_download(app, state.map.clone(), state.partial.clone(), job).await;
    if started.is_err() {
        state.map.lock().unwrap().remove(&id);
    }
    started
}

async fn prepare_download(app: AppHandle, map: Arc<Mutex<HashMap<String, Running>>>, partial: Arc<Mutex<HashMap<String, WorkDir>>>, mut job: JobRequest) -> Result<(), String> {
    let section = trim::Section::parse(&job.section_start, &job.section_end)?;
    // La session (cookies) ne part que vers YouTube/Google, jamais vers un autre site.
    let source = if is_youtube_target(&job.url) { job.cookies_browser.clone() } else { String::new() };
    let (app2, source) = (app.clone(), source);
    let session = tauri::async_runtime::spawn_blocking(move || {
        ipv6_broken(); // peut prendre 3 s : avant le verrou de `launch`, qu'attend « Annuler »
        session::resolve(&app2, &source)
    })
        .await
        .map_err(|e| e.to_string())??;
    if job.dest.trim().is_empty() {
        return Err("Choisissez un dossier de destination.".into());
    }
    guard::prepare(&guard::dir())?;
    let mut target = PathBuf::from(&job.dest);
    let sub = job.subfolder.as_deref().filter(|x| !x.trim().is_empty());
    // Clé USB absente : ce qui était gardé attend son retour.
    let left = target.is_dir().then(|| partial.lock().unwrap().remove(&job.id)).flatten();
    let left = left.filter(|w| w.path.is_dir() && w.path.parent() == Some(&target));
    let resumed = left.is_some();
    let mut work = match left {
        Some(w) => w,
        None => WorkDir::new(&target, &job.id, sub.is_none())?,
    };
    if let Some(sub) = sub {
        target.push(sanitize(sub));
    }

    // Les vidéos d'une playlist déjà rangées, et toujours là, ne sont pas refaites.
    let mut placed: Vec<String> = job.placed.lines().filter(|l| placed_file(l).is_file()).map(String::from).collect();
    let kept = placed.len();
    job.placed = placed.iter().filter_map(|l| Some(format!("{}\n", l.rsplit_once('|')?.0))).collect();
    if kept > 0 {
        let _ = std::fs::write(work.path.join(ARCHIVE), &job.placed);
    }

    let id = job.id.clone();
    // Format audio demandé, si une conversion est nécessaire.
    let audio = (job.mode == "audio" && job.audio_format != "best").then(|| job.audio_format.clone());
    // « Original » d'une vidéo muette : yt-dlp laisse la vidéo telle quelle.
    let original = job.mode == "audio" && job.audio_format == "best";
    let mark = marker();
    let args = [session.args.clone(), build_args(&job, &mark)].concat();
    let mut parallel = args.iter().any(|a| a == "-N");
    job.fragments = 1; // relancé, un morceau à la fois : la reprise est alors exacte
    let one_by_one = [session.args.clone(), build_args(&job, &mark)].concat();
    let (map2, id2, folder) = (map.clone(), id.clone(), work.path.clone());
    let launch = move |args: &[String]| -> Result<(TempDir, Child, mpsc::Receiver<String>), String> {
        let temp = TempDir::new();
        // Même verrou que « Annuler » : rien ne démarre après lui.
        let mut m = map2.lock().unwrap();
        let running = m.get_mut(&id2).filter(|r| !r.cancelled).ok_or("Annulé")?;
        let mut child = ytdlp(&temp)
            .args(args)
            .current_dir(&folder)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("Impossible de lancer yt-dlp : {e}"))?;
        running.pid = child.id();
        running.group = group_with(&child).ok();
        // yt-dlp écrit la progression sur stdout et les étapes de traitement sur stderr.
        let (tx, rx) = mpsc::channel::<String>();
        let (stdout, stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        let tx2 = tx.clone();
        std::thread::spawn(move || lines(stdout).for_each(|l| drop(tx.send(l))));
        std::thread::spawn(move || lines(stderr).for_each(|l| drop(tx2.send(l))));
        Ok((temp, child, rx))
    };
    let first = match launch(&args) {
        Ok(first) => first,
        Err(e) => {
            // yt-dlp bloqué ou en plein remplacement : ce qui était gardé servira au prochain essai.
            if resumed && map.lock().unwrap().get(&id).is_some_and(|r| !r.cancelled) {
                partial.lock().unwrap().insert(id, work);
            }
            return Err(e);
        }
    };

    std::thread::spawn(move || {
        let _awake = Awake::new();
        let emit = |p: &Progress| {
            let _ = app.emit("dl-progress", p.clone());
        };
        let mut p = Progress { id: id.clone(), status: "starting".into(), ..Default::default() };
        emit(&p);

        let mut errors: Vec<String> = Vec::new();
        let mut files: Vec<String> = Vec::new(); // une page peut contenir plusieurs vidéos
        let mut done: HashMap<String, PathBuf> = HashMap::new(); // ceux déjà rangés
        let mut lists: HashMap<String, usize> = HashMap::new(); // playlist -> vidéos prévues
        let mut last_format = String::new();
        let mut last_emit = std::time::Instant::now() - std::time::Duration::from_secs(1);
        let is_cancelled = || map.lock().unwrap().get(&id).map(|r| r.cancelled).unwrap_or(false);
        // yt-dlp annonce un fichier même si la fusion ou la conversion a échoué.
        let folder = work.path.clone();
        let found = |file: &str| {
            let file = work_file(&folder, file)?;
            let is = |kinds: &[&str]| file.extension().is_some_and(|e| kinds.iter().any(|k| e.eq_ignore_ascii_case(k)));
            let converted = audio.as_ref().is_none_or(|a| is(&[a])) && !(original && is(&["mp4", "webm", "mkv", "mov"]));
            // Un raccourci ouvrirait ce que le site a choisi. yt-dlp ne les refuse que depuis juin 2026.
            (converted && !is(&["url", "desktop", "webloc"])).then_some(file)
        };
        let mut running = Some(first);
        let mut retried = false;
        let mut relaunched = 0;
        let mut no_subs = None;
        let mut safe = true; // ce qui est dans le dossier peut être repris
        let mut success = false;
        while let Some((temp, mut child, rx)) = running.take() {
            let mut received = false; // des données sont arrivées pendant cet essai
            let mut flowing = false; // un flux est en train d'arriver
            let mut changed = false; // le site a changé le fichier
            loop {
                let line = match rx.recv_timeout(std::time::Duration::from_secs(10)) {
                    Ok(line) => line,
                    // yt-dlp réessaie sans rien dire : la vitesse affichée ne vaut plus rien.
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if flowing && p.stage.is_none() {
                            (p.speed, p.eta) = (None, None);
                            p.stage = Some("Le site ne répond plus, nouvel essai…".into());
                            emit(&p);
                        }
                        continue;
                    }
                    Err(_) => break,
                };
                // Sans ce début, c'est un message de yt-dlp : il peut contenir n'importe quel texte du site.
                let said = line.strip_prefix(mark.as_str()).unwrap_or_default();
                if let Some(rest) = said.strip_prefix("PROG|") {
                    let f: Vec<&str> = rest.split('|').collect();
                    // Format « NA » : un sous-titre, pas la vidéo ni l'audio.
                    if f.len() < 8 || f[6] == "NA" {
                        continue;
                    }
                    if let (true, Some(size)) = (f[0] == "downloading", num(f[2])) {
                        changed = work.changed(f[7], size) && files.is_empty() && relaunched < 20;
                        if changed {
                            if let Some(r) = map.lock().unwrap().get_mut(&id) {
                                r.halt();
                            }
                            break;
                        }
                    }
                    if f[6] != last_format {
                        last_format = f[6].to_string();
                        p.stream += 1;
                    }
                    p.status = "downloading".into();
                    // Après l'image, le son peut se faire attendre autant qu'elle.
                    flowing = true;
                    // « finished » seul : un fichier déjà complet, rien de nouveau.
                    received |= f[0] == "downloading";
                    p.stage = None;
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
                } else if let Some(rest) = said.strip_prefix("PP|") {
                    if let Some(("started", pp)) = rest.split_once('|').filter(|(_, pp)| !BEFORE.contains(pp)) {
                        flowing = false;
                        p.status = "processing".into();
                        p.stage = Some(pp_label(pp));
                        p.speed = None;
                        p.eta = None;
                        emit(&p);
                    }
                } else if let Some(video) = said.strip_prefix("FILE|").and_then(|r| read_json(r.as_bytes()).ok()) {
                    let file = s(&video, "filepath").unwrap_or_default();
                    files.push(file.clone());
                    // Une autre vidéo peut suivre, au même format : la compter aussi.
                    last_format.clear();
                    p.stream = p.stream.max(2);
                    // Rangée tout de suite : annuler une playlist, ou fermer l'app, ne doit pas effacer ses vidéos
                    // finies. À la fin seulement : un extrait, qui reste à couper, et un échec, à expliquer.
                    let ready = found(&file).filter(|_| section.is_none());
                    if let Some(Ok(f)) = ready.map(|f| place(&f, &target, &f.file_stem().unwrap_or_default().to_string_lossy())) {
                        if let Some(line) = placed_line(&video, &f) {
                            placed.push(line);
                            if lists.values().sum::<usize>() > 1 {
                                emit(&Progress { placed: Some(placed.join("\n")), ..p.clone() });
                            }
                        }
                        done.insert(file, f);
                    }
                } else if let Some((n, list)) = said.strip_prefix("LIST|").and_then(|r| r.split_once('|')) {
                    lists.insert(list.to_string(), n.parse().unwrap_or(0));
                } else if let Some(subs) = said.strip_prefix("SUBS|") {
                    no_subs = no_subs.or(missing_subs(subs));
                } else if let Some(live) = said.strip_prefix("LIVE|") {
                    if live == "True" {
                        errors.push(format!("ERROR: {LIVE}"));
                    }
                } else if let Some(rest) = said.strip_prefix("RES|") {
                    let v: Vec<Option<f64>> = rest.split('|').map(num).collect();
                    if let [w, Some(h), fps] = v[..] {
                        let r = resolution(w.unwrap_or(h), h);
                        p.resolution = Some(match fps {
                            Some(f) if f > 31.0 => format!("{r}p{f:.0}"),
                            _ => format!("{r}p"),
                        });
                    }
                } else if !line.trim().is_empty() && !line.starts_with("WARNING") {
                    errors.push(line.trim().to_string());
                    if errors.len() > 20 {
                        errors.remove(0);
                    }
                }
            }

            // Le code de retour signale aussi les étapes secondaires ratées : ce qui
            // compte est d'avoir reçu un fichier, annoncé seulement une fois complet.
            success = child.wait().is_ok_and(|s| s.success());
            // Windows peut redonner ce numéro à un autre programme : « Annuler » l'oublie.
            if let Some(r) = map.lock().unwrap().get_mut(&id) {
                r.pid = 0;
            }
            drop(temp);
            // yt-dlp.exe plante parfois au démarrage, sans rapport avec la vidéo.
            // Un lien expire après quelques heures, ou est refusé en route (403) : relancer en
            // demande un nouveau, et yt-dlp reprend ce qui est déjà dans le dossier.
            let seen = |x: &str| errors.iter().any(|l| l.contains(x));
            let expired = seen("HTTP Error 403") && (received || !retried) && relaunched < 20;
            safe = if changed { work.restart() } else { !files.is_empty() || !parallel || !received || restart_unsure(&work.path) };
            if files.is_empty() && safe && (changed || expired || !retried && seen(CRASH)) && !is_cancelled() {
                retried = true;
                relaunched += 1;
                p.stream = 0;
                last_format.clear();
                parallel &= !expired;
                match launch(if parallel { &args } else { &one_by_one }) {
                    Ok(again) => {
                        errors.clear();
                        running = Some(again);
                    }
                    Err(e) => errors.push(e),
                }
            }
        }
        drop(session);
        p.speed = None;
        p.eta = None;

        // Une entrée de la file peut être une playlist entière : dire ce qui y manque.
        // Reste « terminé », car réessayer reprendrait aussi les vidéos déjà là.
        let planned: usize = lists.values().sum();
        let reason = reason(&errors).unwrap_or_else(|| "Échec du téléchargement".into());
        // Une playlist reprise peut n'avoir plus rien à donner : le reste en a été retiré, ou y est deux fois.
        let nothing_left = kept > 0 && success && errors.is_empty();
        let got = kept + files.len();
        let incomplete = (planned > got && !nothing_left)
            .then(|| format!("{got} vidéos sur {planned} téléchargées. Dernière erreur : {reason}"));
        let stopped = (planned > 1 && !done.is_empty()).then(|| format!("{} vidéos sur {planned} téléchargées.", kept + done.len()));
        let no_sponsors = errors
            .iter()
            .any(|l| l.starts_with("ERROR") && l.contains("SponsorBlock"))
            .then(|| "Les sponsors n'ont pas été coupés : le service SponsorBlock ne répond pas.".to_string());
        let mut keep_work = false;
        // Coupé pendant le téléchargement, et non par une fusion ratée ou un disque plein.
        // Ou réessayé trop tôt, avant le retour d'internet : ce qui était gardé le reste.
        let full = errors.iter().any(|l| l.contains("No space left"));
        let cut_short = files.is_empty() && (p.status == "downloading" || resumed && p.status == "starting") && !full && safe && !is_cancelled();
        let result = if is_cancelled() && (done.is_empty() || planned > 1) {
            Err(String::new())
        } else if files.is_empty() && !nothing_left {
            Err(reason)
        } else {
            let mut finish = |file: &String| {
                let file = found(file).ok_or_else(|| reason.clone())?;
                let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let (file, stem) = match section {
                    None => (file, stem),
                    Some(section) => {
                        p.status = "processing".into();
                        let mut shown = -1;
                        let (f, label) = trim::cut(&file, section, &mut |pid, done| {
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
                        })?;
                        (f, format!("{stem} {label}"))
                    }
                };
                if is_cancelled() {
                    return Err(String::new());
                }
                place(&file, &target, &stem).map_err(|e| {
                    // Fichier complet mais impossible à ranger : ne pas le perdre.
                    keep_work = true;
                    format!("{e}. La vidéo est restée dans {}", file.display())
                })
            };
            // Un fichier raté ne doit pas faire perdre les suivants.
            let (mut last, mut failed) = (placed.last().map(|l| placed_file(l)), None);
            for file in &files {
                match done.remove(file).map_or_else(|| finish(file), Ok) {
                    Ok(f) => last = Some(f),
                    Err(e) => {
                        failed.get_or_insert(e);
                        if is_cancelled() {
                            break;
                        }
                    }
                }
            }
            match failed {
                Some(e) => Err(e),
                None => last.ok_or_else(|| "yt-dlp n'a produit aucun fichier.".to_string()),
            }
        };

        if keep_work {
            work.keep()
        } else if cut_short {
            partial.lock().unwrap().insert(id.clone(), work);
        } else {
            drop(work)
        }
        let cancelled = map.lock().unwrap().remove(&id).map(|r| r.cancelled).unwrap_or(false);
        p.stage = None;
        match result {
            // Annulé trop tard : le fichier est déjà rangé, autant le dire.
            Ok(f) => {
                app.state::<Downloads>().done.lock().unwrap().push(id);
                p.status = "done".into();
                p.message = incomplete.or(no_sponsors).or(no_subs.map(String::from));
                p.percent = Some(100.0);
                p.total = std::fs::metadata(&f).ok().map(|m| m.len() as f64).or(p.total);
                p.file = Some(f.to_string_lossy().into_owned());
            }
            Err(_) if cancelled => {
                p.status = "cancelled".into();
                p.message = stopped;
            }
            Err(e) => {
                p.status = "error".into();
                p.message = Some(e);
            }
        }
        emit(&p);
    });
    Ok(())
}

#[link(name = "kernel32")]
extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
    fn GetCurrentThreadId() -> u32;
}
const ES_CONTINUOUS: u32 = 0x8000_0000;
const ES_SYSTEM_REQUIRED: u32 = 1;

/// Empêche la mise en veille automatique du PC tant qu'il existe ; l'écran peut
/// s'éteindre. Windows retient la demande par fil d'exécution, et l'oublie avec lui.
struct Awake;

impl Awake {
    fn new() -> Self {
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        Awake
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        unsafe {
            // Repart du délai complet : le téléchargement suivant a le temps de se préparer.
            SetThreadExecutionState(ES_SYSTEM_REQUIRED);
            SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
}

/// Tue un processus et ses enfants (yt-dlp lance ffmpeg).
fn kill(pid: u32) {
    if pid == 0 {
        return; // déjà fini
    }
    let _ = command("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).status();
}

/// L'échec est retiré de la liste : ce qu'il avait gardé pour « Réessayer » aussi.
#[tauri::command(async)]
fn forget_download(state: State<Downloads>, id: String) {
    let work = state.partial.lock().unwrap().remove(&id);
    drop(work);
}

#[tauri::command(async)] // hors du fil principal : l'arrêt prend un instant
fn cancel_download(state: State<Downloads>, id: String) {
    let mut map = state.map.lock().unwrap();
    if let Some(r) = map.get_mut(&id) {
        r.stop();
    }
}

// ---------------------------------------------------------------------------
// Commandes : utilitaires
// ---------------------------------------------------------------------------

#[tauri::command]
async fn pick_folder(start: Option<String>) -> Option<String> {
    let mut d = rfd::AsyncFileDialog::new().set_title(tr([
        "Choisir le dossier de destination",
        "Choose the destination folder",
        "Elegir la carpeta de destino",
        "Zielordner wählen",
        "Escolher a pasta de destino",
    ]));
    if let Some(s) = start.filter(|s| Path::new(s).is_dir()) {
        d = d.set_directory(s);
    }
    d.pick_folder().await.map(|f| f.path().to_string_lossy().into_owned())
}

/// Ce que « Ouvrir » peut lancer. Un site choisit l'extension de son fichier : une liste de lecture,
/// une page ou un raccourci mènerait ailleurs.
const MEDIA: [&str; 49] = [
    "mp4", "m4v", "mkv", "webm", "mov", "avi", "flv", "f4v", "wmv", "asf", "mpg", "mpeg", "m2v", "ts", "mts", "m2ts", "vob", "ogv", "ogm", "3gp", "3g2", "divx", "mxf", "rm",
    "mp3", "m4a", "m4b", "m4r", "mka", "aac", "opus", "ogg", "oga", "spx", "flac", "wav", "wma", "weba", "aif", "aiff", "ape", "ac3", "dts",
    "jpg", "jpeg", "png", "webp", "gif", "avif",
];

fn can_open(path: &Path) -> bool {
    path.is_dir() || path.extension().is_some_and(|e| MEDIA.iter().any(|m| e.eq_ignore_ascii_case(m)))
}

#[tauri::command(async)] // un disque réseau absent peut faire attendre
fn open_path(path: String, select: bool) -> Result<(), String> {
    // Les autres sont seulement montrés dans leur dossier.
    let select = select || !can_open(Path::new(&path));
    explore(&path, select).map(|_| ())
}

fn explore(path: &str, select: bool) -> Result<Child, String> {
    // L'explorateur ouvrirait Documents sans rien dire.
    if !Path::new(path).exists() {
        return Err(format!("Introuvable, déplacé ou supprimé : {path}"));
    }
    // Chemin absolu : jamais un « explorer.exe » posé ailleurs dans le PATH.
    let explorer = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("explorer.exe");
    let mut c = Command::new(explorer);
    #[cfg(windows)]
    {
        if select {
            c.raw_arg(format!("/select,\"{}\"", path.replace('/', "\\")));
        } else {
            // Guillemets explicites : l'explorateur coupe un chemin aux virgules.
            c.raw_arg(format!("\"{}\"", path.replace('/', "\\")));
        }
    }
    c.spawn().map_err(|e| e.to_string())
}

#[tauri::command]
fn read_clipboard() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

/// Tout ce que l'app a lancé, elle comprise. Windows le ferme à la fin de l'app.
static CHILDREN: OnceLock<win32job::Job> = OnceLock::new();

/// Lie yt-dlp et ffmpeg à l'app : Windows les arrête avec elle, même si elle est
/// fermée de force (mise à jour, plantage).
fn stop_children_with_app() -> Result<(), win32job::JobError> {
    let job = win32job::Job::create()?;
    let mut info = job.query_extended_limit_info()?;
    info.limit_kill_on_job_close();
    job.set_extended_limit_info(&info)?;
    job.assign_current_process()?;
    let _ = CHILDREN.set(job);
    Ok(())
}

/// Fermeture pendant un téléchargement : demande, puis arrête et nettoie tout.
fn confirm_close(app: AppHandle) {
    let state = app.state::<Downloads>();
    if state.asking.swap(true, Ordering::Relaxed) {
        return;
    }
    let (map, asking, closing) = (state.map.clone(), state.asking.clone(), state.closing.clone());
    std::thread::spawn(move || {
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("YoutubeDL Studio")
            .set_description(tr([
                "Des téléchargements sont en cours. Quitter quand même ? L'app vous proposera de les reprendre au prochain lancement.",
                "Downloads are still running. Quit anyway? The app will offer to resume them next time.",
                "Hay descargas en curso. ¿Salir de todos modos? La app te propondrá retomarlas la próxima vez.",
                "Es laufen noch Downloads. Trotzdem beenden? Die App bietet beim nächsten Start an, sie fortzusetzen.",
                "Há downloads em andamento. Sair mesmo assim? O app vai propor retomá-los na próxima vez.",
            ]))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if answer != rfd::MessageDialogResult::Yes {
            asking.store(false, Ordering::Relaxed);
            return;
        }
        {
            let mut m = map.lock().unwrap();
            closing.store(true, Ordering::Relaxed);
            for r in m.values_mut() {
                r.stop();
            }
        }
        for _ in 0..50 {
            if map.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        quit(&app);
    });
}

/// Ferme la fenêtre d'abord : `exit` arrête tout de suite, avant que WebView2 ait
/// enregistré la session YouTube et les derniers réglages.
fn quit(app: &AppHandle) {
    if !main_window(app).is_some_and(|w| w.destroy().is_ok()) {
        leave(app);
    }
}

/// Fenêtre fermée. Les cookies d'une analyse en cours resteraient.
fn leave(app: &AppHandle) {
    app.state::<Downloads>().partial.lock().unwrap().clear();
    session::clean_leftovers();
    app.exit(0);
}

// ---------------------------------------------------------------------------
// Fenêtre
// ---------------------------------------------------------------------------
// WebView2, qui dessine l'interface, est un programme à part. Il peut s'arrêter sans l'app, surtout
// à cause d'un logiciel qui s'affiche par-dessus les autres (RivaTuner) : la fenêtre resterait vide.

/// Numéro de la fenêtre de l'app : une autre la remplace quand son affichage s'arrête.
static WINDOW: AtomicUsize = AtomicUsize::new(0);
/// Affichage arrêté : plus de page, et la session YouTube est illisible.
static LOST: AtomicBool = AtomicBool::new(false);
static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);

fn window_label(number: usize) -> String {
    format!("main-{number}")
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(&window_label(WINDOW.load(Ordering::Relaxed)))
}

fn open_window(app: &AppHandle, mut config: WindowConfig) -> tauri::Result<()> {
    let number = WINDOW.load(Ordering::Relaxed) + 1;
    config.label = window_label(number);
    // Rien d'autre que l'interface : un lien ou un fichier déposé ne doit jamais prendre sa place.
    let mut window = WebviewWindowBuilder::from_config(app, &config)?.on_navigation(|url| url.host_str() == Some("tauri.localhost"));
    if number > 1 {
        // La page d'avant n'a pas vu finir ces téléchargements.
        let done = serde_json::json!(*app.state::<Downloads>().done.lock().unwrap());
        window = window.initialization_script(format!("window.reopened = {done};"));
    }
    // WebView2 peut mourir juste ici : son absence est alors le seul signe, car l'appel ne revient pas.
    let (opened, opening) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let mut absent = 0; // secondes
        while absent < 10 {
            if opening.recv_timeout(std::time::Duration::from_secs(1)) != Err(mpsc::RecvTimeoutError::Timeout) {
                return;
            }
            let alone = CHILDREN.get().and_then(|c| c.query_process_id_list().ok()).is_some_and(|l| l.len() == 1);
            absent = if alone { absent + 1 } else { 0 };
        }
        stop_waiting();
    });
    let window = window.build()?;
    drop(opened);
    WINDOW.store(number, Ordering::Relaxed);
    LOST.store(false, Ordering::Relaxed);
    let app = app.clone();
    window.with_webview(move |view| {
        let app2 = app.clone();
        let failed = ProcessFailedEventHandler::create(Box::new(move |_, event| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
            if let Some(e) = event {
                unsafe { e.ProcessFailedKind(&mut kind)? };
            }
            match kind {
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                    let app3 = app2.clone();
                    std::thread::spawn(move || {
                        let (free, waiting) = mpsc::channel::<()>();
                        let _ = app3.run_on_main_thread(move || drop(free));
                        if waiting.recv_timeout(std::time::Duration::from_secs(3)) == Err(mpsc::RecvTimeoutError::Timeout) {
                            stop_waiting();
                        }
                    });
                    replace_window(&app2, number)
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => check_page(&app2, number),
                _ => {} // les autres, WebView2 les relance lui-même
            }
            Ok(())
        }));
        let watched = unsafe { view.controller().CoreWebView2().and_then(|w| w.add_ProcessFailed(&failed, &mut 0)) };
        if watched.is_err() {
            replace_window(&app, number); // déjà arrêté
        }
    })
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> *mut std::ffi::c_void;
    fn GetSystemMetrics(index: i32) -> i32;
    fn PostThreadMessageW(thread: u32, message: u32, w: usize, l: isize) -> i32;
}
const WM_QUIT: u32 = 0x12;
const SM_SHUTTINGDOWN: i32 = 0x2000;

/// Mort, WebView2 ne répond pas à ce que l'app venait de lui demander, et le fil principal attendrait
/// sans fin. Ce message arrête cette attente, qui rend une erreur. En dehors d'elle, il fermerait l'app.
fn stop_waiting() {
    unsafe { PostThreadMessageW(MAIN_THREAD.load(Ordering::Relaxed), WM_QUIT, 0, 0) };
}

/// Page occupée, ou bloquée pour de bon ? Elle ne répond que si elle avance encore.
fn check_page(app: &AppHandle, number: usize) {
    let app = app.clone();
    std::thread::spawn(move || {
        let (tx, rx) = mpsc::channel();
        if let Some(w) = main_window(&app) {
            let _ = w.eval_with_callback("0", move |_| {
                let _ = tx.send(());
            });
        }
        if rx.recv_timeout(std::time::Duration::from_secs(20)) == Err(mpsc::RecvTimeoutError::Timeout) {
            replace_window(&app, number);
        }
    });
}

/// Rouvre l'affichage, à la même place. Les téléchargements en cours finissent d'abord : la page
/// perdue ne les suit plus, mais rien ne les arrête. Réduite, la fenêtre attend d'être rouverte.
fn replace_window(app: &AppHandle, number: usize) {
    if number != WINDOW.load(Ordering::Relaxed) || LOST.swap(true, Ordering::Relaxed) {
        return; // déjà remplacée, ou en train de l'être
    }
    let app = app.clone();
    std::thread::spawn(move || {
        static TIMES: Mutex<Vec<std::time::Instant>> = Mutex::new(Vec::new());
        let mut times = TIMES.lock().unwrap();
        let state = app.state::<Downloads>();
        let busy = || !state.map.lock().unwrap().is_empty();
        let shutdown = || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0; // Windows ferme tout, WebView2 aussi
        let old = main_window(&app);
        if let Some(w) = old.as_ref().filter(|_| busy()) {
            let _ = w.set_title(tr([
                "YoutubeDL Studio : l'affichage revient à la fin des téléchargements",
                "YoutubeDL Studio: the display comes back when the downloads finish",
                "YoutubeDL Studio: la pantalla vuelve cuando terminen las descargas",
                "YoutubeDL Studio: Die Anzeige kommt nach den Downloads zurück",
                "YoutubeDL Studio: a tela volta quando os downloads terminarem",
            ]));
        }
        loop {
            while busy() || shutdown() || state.closing.load(Ordering::Relaxed) || old.as_ref().is_some_and(|w| w.is_minimized().unwrap_or(false)) {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            times.retain(|t| t.elapsed().as_secs() < 60);
            if times.len() == 2 {
                return give_up(&app);
            }
            let mut config = app.config().app.windows[0].clone();
            if let Some(w) = &old {
                // Derrière une autre, la fenêtre y reste.
                let front = unsafe { GetForegroundWindow() };
                config.focus = app.webview_windows().values().any(|w| w.hwnd().is_ok_and(|h| h.0 == front));
                config.maximized = w.is_maximized().unwrap_or(false);
                if let (Ok(at), Ok(size), Ok(scale)) = (w.outer_position(), w.inner_size(), w.scale_factor()) {
                    let inside = if config.maximized { 100 } else { 0 }; // agrandie, son coin dépasse de l'écran
                    (config.center, config.x, config.y) = (false, Some((at.x + inside) as f64 / scale), Some((at.y + inside) as f64 / scale));
                    if !config.maximized {
                        (config.width, config.height) = (size.width as f64 / scale, size.height as f64 / scale);
                    }
                }
            }
            let maximized = config.maximized;
            let opened = open_window(&app, config).is_ok();
            times.push(std::time::Instant::now());
            if opened {
                if let Some(w) = main_window(&app).filter(|_| maximized) {
                    let _ = w.maximize(); // sinon oublié quand elle s'ouvre derrière une autre
                }
                // La connexion à YouTube, vide elle aussi, est abandonnée : la session d'avant revient.
                for w in [old, app.get_webview_window("login")].into_iter().flatten() {
                    let _ = w.destroy();
                }
                return;
            }
        }
    });
}

/// L'affichage s'arrête à chaque fois : insister ne servirait à rien.
fn give_up(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        let _ = w.hide();
    }
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("YoutubeDL Studio")
        .set_description(tr([
            "L'affichage s'arrête à chaque ouverture. Un logiciel qui s'affiche par-dessus les autres (RivaTuner, MSI Afterburner…) en est souvent la cause : fermez-le, ou redémarrez le PC, puis rouvrez l'app. Sinon, réinstallez Microsoft Edge WebView2.",
            "The display stops every time it opens. Software that draws over other apps (RivaTuner, MSI Afterburner…) is often the cause: close it, or restart the PC, then open the app again. Otherwise, reinstall Microsoft Edge WebView2.",
            "La pantalla se detiene cada vez que se abre. La causa suele ser un programa que se muestra encima de los demás (RivaTuner, MSI Afterburner…): ciérralo, o reinicia el PC, y vuelve a abrir la app. Si no, reinstala Microsoft Edge WebView2.",
            "Die Anzeige stoppt bei jedem Öffnen. Oft liegt es an einem Programm, das andere überlagert (RivaTuner, MSI Afterburner…): Schließen Sie es oder starten Sie den PC neu und öffnen Sie die App wieder. Andernfalls installieren Sie Microsoft Edge WebView2 neu.",
            "A tela para toda vez que é aberta. A causa costuma ser um programa que aparece por cima dos outros (RivaTuner, MSI Afterburner…): feche-o, ou reinicie o PC, e abra o app de novo. Se não resolver, reinstale o Microsoft Edge WebView2.",
        ]))
        .show();
    quit(app);
}

fn main() {
    if let Some(code) = guard::run() {
        std::process::exit(code);
    }
    let _ = stop_children_with_app();
    MAIN_THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed);
    // WebView2 garde parfois plusieurs minutes en mémoire les réglages et la file : un arrêt brutal les
    // perdrait. Avec cette option, ils sont sur le disque en une seconde. Lue par toutes les fenêtres.
    let args = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", args + " --enable-aggressive-domstorage-flushing");
    tauri::Builder::default()
        // Une seule app à la fois : relancer remet la fenêtre ouverte au premier plan.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = main_window(app) {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .setup(|app| {
            if let Err(e) = open_window(app.handle(), app.config().app.windows[0].clone()) {
                if tauri::webview_version().is_err() {
                    return Err(e.into()); // WebView2 n'est pas installé : Tauri vient de l'afficher
                }
                replace_window(app.handle(), 0);
            }
            session::clean_leftovers();
            let _ = std::fs::remove_dir_all(temp_root());
            let _ = std::fs::remove_dir_all(data_dir().join("update"));
            clean_work_dirs();
            clean_old_tools();
            Ok(())
        })
        .manage(Downloads::default())
        .invoke_handler(tauri::generate_handler![
            check_tools,
            install_tools,
            update_ytdlp,
            check_updates,
            set_language,
            session::session_sources,
            session::youtube_status,
            session::youtube_login,
            session::youtube_logout,
            analyze,
            start_download,
            forget_download,
            cancel_download,
            pick_folder,
            open_path,
            read_clipboard
        ])
        .on_window_event(|w, e| {
            if w.label() != window_label(WINDOW.load(Ordering::Relaxed)) {
                return;
            }
            match e {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    if !w.state::<Downloads>().map.lock().unwrap().is_empty() {
                        api.prevent_close();
                        confirm_close(w.app_handle().clone());
                    } else if session::LOGIN_OPEN.load(Ordering::Relaxed) {
                        // Laisse la connexion abandonnée remettre la session d'avant.
                        api.prevent_close();
                        let app = w.app_handle().clone();
                        if let Some(login) = app.get_webview_window("login") {
                            let _ = login.close();
                        }
                        std::thread::spawn(move || {
                            for _ in 0..100 {
                                if !session::LOGIN_OPEN.load(Ordering::Relaxed) {
                                    break;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(100));
                            }
                            quit(&app);
                        });
                    }
                }
                // Ne pas laisser tourner l'app pour une fenêtre YouTube restée ouverte.
                tauri::WindowEvent::Destroyed => leave(w.app_handle()),
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de YoutubeDL Studio");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_a_dead_ipv6() {
        // Accepte la connexion, puis ne répond jamais.
        let silent = std::net::TcpListener::bind("[::1]:0").unwrap();
        let dead = [silent.local_addr().unwrap()];
        let good: Vec<_> = ("www.youtube.com", 443).to_socket_addrs().unwrap().filter(|a| a.is_ipv4()).collect();
        let begun = std::time::Instant::now();
        assert!(only_ipv4_works(&good, &dead));
        assert!(begun.elapsed().as_secs() < 6);
        assert!(!only_ipv4_works(&good, &[])); // pas d'IPv6 : rien à éviter
        assert!(!only_ipv4_works(&good, &good)); // le second chemin répond
        assert!(!only_ipv4_works(&[], &dead)); // hors ligne : ne rien imposer
    }

    #[test]
    fn stops_a_silent_program() {
        let ms = std::time::Duration::from_millis;
        let run = |script: &str, start, silence| {
            let mut c = command("cmd");
            c.raw_arg(format!("/d /c \"{script}\""));
            watched(c, ms(start), ms(silence)).unwrap()
        };
        let begun = std::time::Instant::now();
        assert!(run("ping -n 30 127.0.0.1 >nul", 700, 20000).is_err_and(|start| start));
        assert!(run("echo a& ping -n 30 127.0.0.1 >nul", 20000, 700).is_err_and(|start| !start));
        assert!(begun.elapsed().as_secs() < 15);
        let out = run("echo a& echo b>&2& exit 3", 20000, 20000).unwrap();
        assert_eq!((out.status.code(), out.stdout.as_slice(), out.stderr.as_slice()), (Some(3), &b"a\r\n"[..], &b"b\r\n"[..]));
    }

    #[test]
    fn lines_survive_bad_encoding() {
        let v: Vec<String> = lines(&b"FILE|\xc9t\xe9.mp4\r\nsuite\n"[..]).collect();
        assert_eq!(v, ["FILE|\u{fffd}t\u{fffd}.mp4", "suite"]);
    }

    #[test]
    fn the_window_opens_dark_and_can_talk_to_the_app() {
        let json = |s: &str| serde_json::from_str::<Value>(s).unwrap();
        let window = &json(include_str!("../tauri.conf.json"))["app"]["windows"][0];
        // Le fond de la page, sinon un éclair blanc à l'ouverture et des bandes blanches en agrandissant.
        let background = format!("--bg: {};", window["backgroundColor"].as_str().unwrap());
        assert!(include_str!("../ui/style.css").contains(&background));
        assert_eq!(window["theme"], "Dark");
        // Le nom qui a les permissions, sinon la page ne reçoit plus rien de l'app.
        assert_eq!(json(include_str!("../capabilities/default.json"))["windows"][0], "main-*");
        assert_eq!(window_label(2), "main-2");
        // Sans ces adresses, la page ne joint plus l'app et n'affiche plus de miniatures.
        let config = json(include_str!("../tauri.conf.json"));
        let csp = config["app"]["security"]["csp"].as_str().unwrap();
        for part in ["default-src 'self'", "connect-src ipc: http://ipc.localhost", "img-src 'self' http: https:", "style-src 'self' 'unsafe-inline'"] {
            assert!(csp.split("; ").any(|x| x == part), "{part}");
        }
    }

    #[test]
    fn the_pc_stays_awake_during_a_download() {
        // Chaque appel rend l'état précédent de ce fil.
        let state = || unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        let awake = Awake::new();
        assert_eq!(state(), ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
        drop(awake);
        drop(Awake::new());
        assert_eq!(state(), ES_CONTINUOUS);
    }

    #[test]
    fn an_unsure_stream_restarts() {
        let work = std::env::temp_dir().join(format!("ydl-unsure-{}", std::process::id()));
        let file = |f: &str| work.join("00001-137+140").join(f);
        std::fs::create_dir_all(file("")).unwrap();
        for f in ["a.f137.mp4.part", "a.f140.m4a.part", "a.f140.m4a.ytdl", "a.f140.m4a.part-Frag5"] {
            std::fs::write(file(f), "x").unwrap();
        }
        assert!(restart_unsure(&work));
        assert!(!file("a.f140.m4a.part").exists());
        assert!(file("a.f137.mp4.part").exists() && file("a.f140.m4a.part-Frag5").exists());
        std::fs::remove_dir_all(work).unwrap();
    }

    #[test]
    fn missing_subtitles_are_reported() {
        assert!(missing_subs("NA").is_some() && missing_subs("null").is_some() && missing_subs("{}").is_some());
        assert!(missing_subs(r#"{"fr":{"ext":"vtt","filepath":"a.vtt"}}"#).is_none());
        assert!(missing_subs(r#"{"fr":{"filepath":"a.vtt"},"en":{"ext":"vtt"}}"#).unwrap().contains("refusé"));
    }

    #[test]
    fn the_useful_error_is_shown() {
        let r = |l: &[&str]| reason(&l.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!(r(&["ERROR: Video unavailable", "autre"]).as_deref(), Some("Video unavailable"));
        assert_eq!(r(&["Traceback", "MemoryError", "[PYI-12:ERROR] Failed to execute script"]).as_deref(), Some("MemoryError"));
        assert_eq!(r(&["[PYI-12:ERROR] Failed to extract"]).as_deref(), Some("[PYI-12:ERROR] Failed to extract"));
        assert_eq!(r(&["", " "]), None);
    }

    #[test]
    fn versions_are_compared() {
        assert!(at_least("2026.12.12.232845", MIN_YTDLP) && at_least("2025.11.12", MIN_YTDLP));
        assert!(!at_least("2025.10.22", MIN_YTDLP));
        assert!(at_least("v22.1.0", [22, 0, 0]) && !at_least("v20.19.5", [22, 0, 0]));
        assert!(at_least("2.10.1", [2, 3, 0]) && !at_least("inconnu", [2, 3, 0]));
    }

    #[test]
    fn versions_from_every_source_compare() {
        assert_eq!(numbers("9.1\n"), [9, 1, 0]);
        assert_eq!(numbers("v2.9.9"), [2, 9, 9]);
        assert_eq!(numbers("n8.0.1-full_build-www.gyan.dev"), [8, 0, 1]);
        assert!(numbers("1.10.0") > numbers("1.9.3"));
        assert_eq!(numbers("<html>"), [0; 3]);
    }

    #[test]
    fn components_install_together_and_the_app_last() {
        let names = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let log = Mutex::new(Vec::new());
        let install = |c: &str| {
            log.lock().unwrap().push(format!("{c} commence"));
            std::thread::sleep(std::time::Duration::from_millis(if c == "ytdlp" { 300 } else { 150 }));
            log.lock().unwrap().push(format!("{c} fini"));
            if c == "app" || c == "deno" { Ok(()) } else { Err(format!("{c} en panne")) }
        };
        // Les erreurs gardent l'ordre de la liste, même si la première arrive après.
        assert_eq!(together(&names(&["app", "ytdlp", "ffmpeg", "deno"]), install), Err("ytdlp en panne\nffmpeg en panne".into()));
        let log = log.into_inner().unwrap();
        assert!(log[..3].iter().all(|l| l.ends_with("commence")), "{log:?}");
        assert_eq!(log[5..], ["ytdlp fini", "app commence", "app fini"]);
        assert_eq!(together(&names(&["deno"]), |_| Ok(())), Ok(()));
    }

    #[test]
    fn release_needs_our_setup_and_its_checksum() {
        let make = |url: &str, digest: Value| {
            serde_json::json!({"tag_name": "v1.5.0", "assets": [
                {"name": "source.zip", "browser_download_url": format!("{SETUP_PREFIX}v1.5.0/source.zip"), "digest": "sha256:00"},
                {"name": "YoutubeDL-Studio-Setup-1.5.0.exe", "browser_download_url": url, "digest": digest},
            ]})
        };
        let good = format!("{SETUP_PREFIX}v1.5.0/YoutubeDL-Studio-Setup-1.5.0.exe");
        let r = release_from(&make(&good, "sha256:ABcd".into())).unwrap();
        assert_eq!(r, Release { version: "1.5.0".into(), url: good.clone(), sha256: "abcd".into() });
        assert_eq!(release_from(&make("https://example.com/Setup.exe", "sha256:ab".into())), None);
        assert_eq!(release_from(&make(&good, Value::Null)), None);
    }

    #[test]
    fn resolutions_are_named_like_youtube() {
        for (w, h, want) in [(1920., 1080., 1080), (1080., 1920., 1080), (1920., 804., 1080), (1440., 1080., 1080), (854., 480., 480), (3840., 1608., 2160)] {
            assert_eq!(resolution(w, h), want, "{w}x{h}");
        }
    }

    fn job(more: Value) -> JobRequest {
        let mut v = serde_json::json!({"id": "a", "url": "u", "dest": "C:\\Users\\moi\\Videos", "mode": "video", "quality": "best",
            "container": "mp4", "compat": false, "audioFormat": "mp3", "audioQuality": "0", "template": "title", "embedThumbnail": false,
            "embedMetadata": false, "embedChapters": false, "subtitles": false, "subLangs": "", "sponsorblock": false, "cookiesBrowser": "",
            "rateLimit": "", "fragments": 4, "keepMtime": false, "sectionStart": "", "sectionEnd": ""});
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn titles_fit_in_the_folder() {
        assert!(title_length(&job(serde_json::json!({})), 0) >= 120);
        // Un dossier ordinaire ne coupe pas un titre YouTube (100 au plus).
        assert!(title_length(&job(serde_json::json!({})), 63) >= 100);
        let long = |n: usize| job(serde_json::json!({"dest": "C:\\".to_string() + &"d".repeat(n)}));
        assert!(title_length(&long(150), 0) < 100 && title_length(&long(150), 0) + 153 + 54 <= 259);
        assert_eq!(title_length(&long(300), 0), 20);
    }

    #[test]
    fn a_speed_limit_is_not_multiplied() {
        let has = |more: Value| build_args(&job(more), "").contains(&"-N".to_string());
        assert!(has(serde_json::json!({})) && !has(serde_json::json!({"rateLimit": "2M"})));
    }

    #[test]
    fn folder_names_stay_valid_once_cut() {
        assert_eq!(sanitize(&format!("{} suite du titre", "a".repeat(119))), "a".repeat(119));
        assert_eq!(sanitize(" a/b: c... "), "a_b_ c");
        assert_eq!(sanitize(" . "), "Playlist");
        for (name, want) in [("NUL", "_NUL"), ("con", "_con"), ("Aux.", "_Aux"), ("com1.txt", "_com1.txt"), ("Concert", "Concert"), ("COM0", "COM0"), ("Comédie", "Comédie")] {
            assert_eq!(sanitize(name), want);
        }
    }

    #[test]
    fn a_running_tool_can_be_replaced() {
        let dir = std::env::temp_dir().join(format!("ydl-replace-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (exe, new) = (dir.join("tool.exe"), dir.join("tool.new"));
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut running = command(&exe).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::fs::write(&new, "nouveau").unwrap();
        assert!(std::fs::rename(&new, &exe).is_err(), "Windows doit refuser le remplacement direct");
        replace_file(&new, &exe).unwrap();
        assert!(running.try_wait().unwrap().is_none(), "l'ancien continue");
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "nouveau");
        running.kill().unwrap();
        running.wait().unwrap();
        assert!(remove_dir(&dir));
    }

    #[test]
    fn windows_proxy_setting_is_understood() {
        let p = |x: &str| proxy_address(x);
        assert_eq!(p("10.0.0.1:8080").as_deref(), Some("http://10.0.0.1:8080"));
        assert_eq!(p("http=a:1;https=b:2;ftp=c:3").as_deref(), Some("http://b:2"));
        assert_eq!(p("https=http://a:1").as_deref(), Some("http://a:1"));
        assert_eq!(p("http=a:1"), None); // rien pour https : connexion directe, comme Windows
        assert_eq!((p(""), p("socks=a:1")), (None, None));
    }

    #[test]
    fn a_socks_proxy_works() {
        // Refusé par le proxy absent, et non parce que l'app ne connaît pas SOCKS.
        let agent = ureq::AgentBuilder::new().proxy(ureq::Proxy::new("socks5://127.0.0.1:9").unwrap()).build();
        let e = agent.get("http://example.invalid/").call().unwrap_err().to_string();
        assert!(!e.contains("feature disabled"), "{e}");
    }

    #[test]
    fn page_with_several_videos_keeps_positions() {
        let page = serde_json::json!({"webpage_url": "http://x/p", "entries": [
            {"id": "a", "title": "A", "webpage_url": "http://x/p"},
            {"id": "b", "title": "B", "webpage_url": "http://x/p"},
            {"id": "c", "title": "C", "url": "http://x/c"},
        ]});
        let mut out = Vec::new();
        collect_entries(&page, &mut out);
        assert_eq!(out.iter().map(|e| e.item).collect::<Vec<_>>(), [Some(1), Some(2), None]);
    }

    #[test]
    fn host_is_parsed_strictly() {
        let h = |u: &str| url_host(u);
        assert_eq!(h("https://www.YouTube.com/watch?v=x").as_deref(), Some("www.youtube.com"));
        assert_eq!(h("http://host:8096/a").as_deref(), Some("host"));
        assert_eq!(h("http://user:pass@example.com/p").as_deref(), Some("example.com"));
        assert_eq!(h("http://[::1]:80/").as_deref(), Some("::1"));
        assert_eq!(h("https://example.com./").as_deref(), Some("example.com")); // point final retiré
        // Pas d'URL réseau, ou hôte douteux : refusé (pas de divergence avec yt-dlp).
        assert_eq!(h("ytsearch15:chat mignon"), None);
        assert_eq!(h("not a url"), None);
        assert_eq!(h(r"http://youtube.com\@evil.com/"), Some("evil.com".into())); // « \ » reste dans l'userinfo
        assert_eq!(h("http://evil.com\\.youtube.com/"), None); // barre inverse dans l'hôte -> refus
    }

    #[test]
    fn session_goes_only_to_youtube_google() {
        for u in ["https://www.youtube.com/watch?v=x", "https://youtu.be/x", "https://music.youtube.com/x",
                  "https://redirector.googlevideo.com/v", "ytsearch5:chat", "des mots"] {
            assert!(is_youtube_target(u), "{u}");
        }
        for u in ["https://vimeo.com/1", "http://169.254.169.254/latest/meta-data/", "http://192.168.1.1/",
                  "https://evilyoutube.com/x", "https://youtube.com.evil.net/x"] {
            assert!(!is_youtube_target(u), "{u}");
        }
    }

    #[test]
    fn auto_refine_stays_on_the_playlist_site() {
        // Vraie playlist : les entrées sont du même site.
        assert!(same_site("https://www.youtube.com/watch?v=x", "https://www.youtube.com/playlist?list=PL"));
        assert!(same_site("https://youtu.be/x", "https://www.youtube.com/playlist?list=PL")); // famille Google
        assert!(same_site("https://soundcloud.com/u/s/1", "https://soundcloud.com/u/sets/s"));
        assert!(same_site("https://player.vimeo.com/video/1", "https://vimeo.com/album/9"));
        // Flux hostile : les entrées pointent ailleurs -> pas d'affinage auto.
        assert!(!same_site("http://169.254.169.254/latest/", "http://attacker.example/pl"));
        assert!(!same_site("http://192.168.0.5/admin", "http://attacker.example/pl"));
        assert!(!same_site("https://victim-intranet.example/x", "http://attacker.example/pl"));
    }

    #[test]
    fn blocked_addresses_are_recognized() {
        let v4 = |s: &str| is_blocked_ip(s.parse::<IpAddr>().unwrap());
        for s in ["127.0.0.1", "10.0.0.1", "192.168.1.1", "172.16.0.1", "172.31.255.1", "169.254.169.254",
                  "0.0.0.0", "100.64.0.1", "198.18.0.1", "240.0.0.1", "255.255.255.255", "224.0.0.1",
                  "::1", "::", "fe80::1", "fc00::1", "fd12::1", "::ffff:127.0.0.1"] {
            assert!(v4(s), "doit être bloqué : {s}");
        }
        for s in ["8.8.8.8", "142.250.1.1", "172.15.0.1", "172.32.0.1", "100.63.0.1", "2600::1"] {
            assert!(!v4(s), "doit être autorisé : {s}");
        }
        // Un littéral IP non routable est refusé sans DNS.
        assert!(resolves_to_blocked("http://169.254.169.254/latest/meta-data/"));
        assert!(resolves_to_blocked("http://[::1]:9000/"));
    }

    #[test]
    fn tool_checksums_are_parsed() {
        // Relevé réel de yt-dlp (extrait) : prendre la ligne de « yt-dlp.exe », pas « yt-dlp ».
        let sums = "64dc23fcd1838b1c085d20b4e60c63add7d8847f93348f58f28dc91ddf9a07cf  yt-dlp\n\
                    4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6  yt-dlp.exe\n\
                    838224680e56894d2873fad6441c29a6f52641d96f7ecfd03dd3c799be53a9d7  yt-dlp_win.zip\n";
        assert_eq!(sha256_for(sums, "yt-dlp.exe").as_deref(), Some("4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6"));
        assert_eq!(sha256_for(sums, "ffmpeg.exe"), None);
        // ffmpeg : hash nu. Deno : bloc « Hash : <HEX> » (mis en minuscules).
        assert_eq!(only_sha256("b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd\n").as_deref(),
                   Some("b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd"));
        let deno = "\nAlgorithm : SHA256\nHash      : A450F28DE01BCAD49005EB4A1963883E871C19A0A1F642292882E5D079F3482D\nPath      : C:\\a\\deno-x86_64-pc-windows-msvc.zip\n";
        assert_eq!(only_sha256(deno).as_deref(), Some("a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d"));
        assert!(!is_sha256("xyz") && !is_sha256(&"a".repeat(63)) && is_sha256(&"a".repeat(64)));
    }

    #[test]
    fn a_tampered_download_is_rejected() {
        // sha256("abc") connu : accepté ; tout autre condensé : refusé.
        let path = std::env::temp_dir().join(format!("ydl-sum-{}.bin", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        assert!(check_sha256(&path, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
        assert!(check_sha256(&path, "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD").is_ok()); // casse ignorée
        assert!(check_sha256(&path, &"0".repeat(64)).is_err());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn playlists_of_a_channel_are_not_videos() {
        let e = entry_from(&serde_json::json!({"ie_key": "YoutubeTab", "id": "PL1", "url": "https://www.youtube.com/playlist?list=PL1", "thumbnails": [{"url": "https://i.ytimg.com/a.jpg"}]})).unwrap();
        assert_eq!(e.thumbnail.as_deref(), Some("https://i.ytimg.com/a.jpg"));
        let e = entry_from(&serde_json::json!({"ie_key": "Youtube", "id": "abc"})).unwrap();
        assert_eq!((e.url.as_str(), e.thumbnail.as_deref()), ("https://www.youtube.com/watch?v=abc", Some("https://i.ytimg.com/vi/abc/mqdefault.jpg")));
    }

    #[test]
    fn a_kept_video_survives_a_retry() {
        let dir = std::env::temp_dir().join(format!("ydl-work-{}", std::process::id()));
        let first = WorkDir::new(&dir, "abcdefgh123", true).unwrap();
        let video = first.path.join("video.mp4");
        std::fs::write(&video, "x").unwrap();
        first.keep();
        let second = WorkDir::new(&dir, "abcdefgh123", true).unwrap();
        assert!(second.path.is_dir() && second.path != video.parent().unwrap());
        drop(second);
        assert!(video.is_file());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "rien d'autre ne reste");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn half_an_emoji_in_a_title_does_not_lose_the_file() {
        use std::os::windows::ffi::OsStringExt;
        let dir = std::env::temp_dir().join(format!("ydl-emoji-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name: Vec<u16> = "Vacances ".encode_utf16().chain([0xd83d]).chain(".mp4".encode_utf16()).collect();
        std::fs::write(dir.join(std::ffi::OsString::from_wide(&name)), "x").unwrap();
        recover_name(&dir.join("Vacances .mp4"));
        assert!(dir.join("Vacances .mp4").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn half_an_emoji_does_not_lose_the_list() {
        for (json, title) in [
            (r#"{"t":"Vacances \ud83d"}"#, "Vacances "),
            (r#"{"t":"\ude00a \uD83D\uDE00 \ud83d\ud83d\ude00"}"#, "a \u{1f600} \u{1f600}"),
            // Une vraie barre, suivie de lettres, n'est pas un code.
            (r#"{"t":"\\ud83d \ud83d\\ude00"}"#, r"\ud83d \ude00"),
        ] {
            assert_eq!(s(&read_json(json.as_bytes()).unwrap(), "t").as_deref(), Some(title), "{json}");
        }
        assert!(read_json(br#"{"t":"\ud83"#).is_err());
    }

    #[test]
    fn a_file_changed_by_the_site_starts_again() {
        let dir = std::env::temp_dir().join(format!("ydl-changed-{}", std::process::id()));
        let part = dir.join("00001-137+140").join("a.f137.mp4.part");
        std::fs::create_dir_all(part.parent().unwrap()).unwrap();
        std::fs::write(&part, "x").unwrap();
        let mut w = WorkDir { path: dir.clone(), record: dir.join("note"), sizes: HashMap::new() };
        assert!(!w.changed("a", 5e6) && !w.changed("a", 5e6) && !w.changed("b", 9.0) && !w.changed("a", 5e6 - 60.0));
        assert!(w.changed("a", 6e6));
        assert!(w.restart() && dir.is_dir() && !part.parent().unwrap().exists());
        assert!(!w.changed("a", 5e6), "tout est oublié");
    }

    #[test]
    fn a_stopped_playlist_skips_what_it_has() {
        assert_eq!(placed_file(r"site a|b|C:\V\Titre.mp4"), Path::new(r"C:\V\Titre.mp4"));
        assert!(!placed_file("illisible").is_file());
        let skips = |more: Value| build_args(&job(more), "").contains(&ARCHIVE.to_string());
        assert!(!skips(serde_json::json!({})) && skips(serde_json::json!({"placed": "youtube a\n"})));
    }

    #[test]
    fn a_placed_video_takes_one_line() {
        let line = |site: &str, id: &str| placed_line(&serde_json::json!({"extractor_key": site, "id": id}), Path::new(r"C:\V\Titre.mp4"));
        assert_eq!(line("Youtube", "a b|c").as_deref(), Some(r"youtube a b|c|C:\V\Titre.mp4"));
        assert_eq!((line("Generic", "a"), line("Site", ""), line("Site", "a\nsite b|C:\\autre")), (None, None, None));
    }

    #[test]
    fn a_site_cannot_imitate_our_lines() {
        assert!(marker().len() == 16 && marker() != marker());
        let a = build_args(&job(serde_json::json!({"subtitles": true})), "MARQUE");
        let asked: Vec<_> = a.windows(2).filter(|w| w[0] == "--print" || w[0] == "--progress-template").map(|w| w[1].split_once(':').unwrap().1).collect();
        assert!(asked.len() == 7 && asked.iter().all(|x| x.starts_with("MARQUE")), "{asked:?}");
    }

    #[test]
    fn only_files_of_the_work_folder_are_taken() {
        let dir = std::env::temp_dir().join(format!("ydl-inside-{}", std::process::id()));
        let (work, other) = (dir.join(".ydl-a"), dir.join("autre"));
        let (video, secret) = (work.join("00001-mp4").join("Été 🎉 a | b.mp4".replace('|', "｜")), other.join("secret.mp4"));
        std::fs::create_dir_all(video.parent().unwrap()).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let text = |p: &Path| p.to_string_lossy().into_owned();
        let hidden = text(&video) + ":flux";
        for f in [&text(&video), &text(&secret), &text(&work.join("placed")), &hidden] {
            std::fs::write(f, "x").unwrap();
        }
        // yt-dlp donne un chemin complet, pas toujours écrit comme celui de l'app.
        for f in [text(&video), text(&video).replace('\\', "/"), text(video.strip_prefix(&work).unwrap())] {
            assert_eq!(work_file(&work, &f).as_ref(), Some(&video), "{f}");
        }
        assert!(command("cmd").args(["/c", "mklink", "/J"]).arg(work.join("00002-mp4")).arg(&other).stdout(Stdio::null()).status().unwrap().success());
        assert!(work.join("00002-mp4").join("secret.mp4").is_file());
        for f in [
            &text(&secret), &hidden, &text(&work), &text(&work.join("placed")), &text(video.parent().unwrap()), "",
            r"..\autre\secret.mp4", r"00001-mp4\..\..\autre\secret.mp4", r"00001-mp4\..", r"00002-mp4\secret.mp4",
            r"C:secret.mp4", r"\\?\C:\secret.mp4", r"\\.\pipe\secret.mp4", r"\\127.0.0.1\partage\secret.mp4",
        ] {
            assert_eq!(work_file(&work, f), None, "{f}");
        }
        assert!(secret.is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn open_only_launches_media() {
        let opens = |f: &str| can_open(Path::new(f));
        // Tout ce que l'app produit, puis ce qu'un site peut nommer.
        for f in ["a.mp4", "a.MKV", "a.webm", "a.mp3", "a.m4a", "a.opus", "a.flac", "a.wav", "a.url.gif"] {
            assert!(opens(f), "{f}");
        }
        for f in ["a.url", "a.mp4.lnk", "a.exe", "a.asx", "a.m3u", "a.m3u8", "a.svg", "a.mhtml", "a.html", "mp4", "a.mp4:b.url", ""] {
            assert!(!opens(f), "{f}");
        }
        assert!(can_open(&std::env::temp_dir()));
    }

    #[test]
    fn tools_ignore_what_others_left_on_the_disk() {
        let c = command("yt-dlp");
        for name in ["YTDLP_NO_PLUGINS", "NoDefaultCurrentDirectoryInExePath"] {
            assert!(c.get_envs().any(|(k, v)| k == name && v.is_some_and(|v| v == "1")), "{name}");
        }
    }

    #[test]
    fn stopping_leaves_no_child_behind() {
        for wait in [0, 20, 60] {
            // cmd lance ping, comme yt-dlp.exe lance le vrai yt-dlp.
            let mut child = command("cmd").args(["/c", "ping -n 30 127.0.0.1"]).stdout(Stdio::piped()).spawn().unwrap();
            let mut r = Running { pid: child.id(), cancelled: false, group: Some(group_with(&child).unwrap()) };
            std::thread::sleep(std::time::Duration::from_millis(wait));
            let start = std::time::Instant::now();
            r.stop();
            // Le tube ne se ferme que quand plus aucun processus ne le tient.
            let _ = child.stdout.take().unwrap().read_to_end(&mut Vec::new());
            let _ = child.wait();
            assert!(start.elapsed().as_secs() < 10);
        }
    }

    #[test]
    fn place_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("ydl-place-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Titre v1.5.mp4"), "ancien").unwrap();
        std::fs::write(dir.join("src.mp4"), "nouveau").unwrap();
        let out = place(&dir.join("src.mp4"), &dir, "Titre v1.5").unwrap();
        assert_eq!(out, dir.join("Titre v1.5 (2).mp4"));
        assert_eq!(std::fs::read_to_string(dir.join("Titre v1.5.mp4")).unwrap(), "ancien");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
