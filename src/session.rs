// Session YouTube : YouTube demande parfois de se connecter (« not a bot »).
// Sources possibles : un navigateur déjà connecté, ou la connexion faite dans
// l'app (page Google officielle, cookies gardés par WebView2). L'interface les
// essaie dans l'ordre de `session_sources`.
use crate::{data_dir, main_window};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::webview::{Cookie, PageLoadEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const LOGIN_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26app%3Ddesktop%26next%3D%252F";

/// Arguments yt-dlp de la session. Le fichier de cookies temporaire éventuel
/// est effacé dès que cette valeur est détruite.
#[derive(Default)]
pub struct Session {
    pub args: Vec<String>,
    file: Option<PathBuf>,
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(f) = &self.file {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// Connexion en cours : la session d'avant n'existe plus qu'en mémoire.
pub static LOGIN_OPEN: AtomicBool = AtomicBool::new(false);

fn session_dir() -> PathBuf {
    data_dir().join("session")
}

/// Efface les fichiers laissés par un arrêt brutal.
pub fn clean_leftovers() {
    let _ = std::fs::remove_dir_all(session_dir());
}

/// Ne pas appeler depuis le fil principal (blocage de WebView2 sous Windows).
fn youtube_cookies(app: &AppHandle) -> Vec<Cookie<'static>> {
    main_window(app)
        .and_then(|w| w.cookies_for_url("https://www.youtube.com/".parse().unwrap()).ok())
        .unwrap_or_default()
}

fn is_logged_in(cookies: &[Cookie<'static>]) -> bool {
    cookies.iter().any(|c| c.name() == "LOGIN_INFO")
}

/// Garde la session valide. Google renouvelle régulièrement une partie des
/// cookies, mais seulement quand YouTube est ouvert dans un navigateur ; sans
/// cela la session est refusée après quelques heures alors que ses cookies
/// existent toujours. On ouvre donc YouTube dans une fenêtre invisible.
fn keep_alive(app: &AppHandle) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|t| t.elapsed() < Duration::from_secs(15 * 60)) || app.get_webview_window("login").is_some() {
        return;
    }
    let token = |app: &AppHandle| {
        youtube_cookies(app).iter().find(|c| c.name() == "__Secure-1PSIDTS").map(|c| c.value().to_string())
    };
    let before = token(app);
    let loaded = Arc::new(AtomicBool::new(false));
    let flag = loaded.clone();
    // Noté même en cas d'échec : hors ligne, chaque téléchargement attendrait.
    *last = Some(Instant::now());
    let window = WebviewWindowBuilder::new(app, "keepalive", WebviewUrl::External("https://www.youtube.com/".parse().unwrap()))
        .visible(false)
        .skip_taskbar(true)
        .focused(false)
        .on_navigation(|u| matches!(u.scheme(), "https" | "about" | "blob" | "data"))
        .on_page_load(move |_, p| {
            if matches!(p.event(), PageLoadEvent::Finished) {
                flag.store(true, Ordering::Relaxed);
            }
        })
        .build();
    let Ok(window) = window else { return };
    // Fini dès que le jeton a changé ; s'il est encore bon, Google n'y touche pas.
    let start = Instant::now();
    let mut loaded_at: Option<Instant> = None;
    while start.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(300));
        if loaded_at.is_none() && loaded.load(Ordering::Relaxed) {
            loaded_at = Some(Instant::now());
        }
        if token(app) != before || loaded_at.is_some_and(|t| t.elapsed() > Duration::from_secs(5)) {
            break;
        }
    }
    let _ = window.destroy();
}

/// Format Netscape, celui que lit `yt-dlp --cookies`.
fn netscape(cookies: &[Cookie<'static>]) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for c in cookies {
        let domain = c.domain().unwrap_or("youtube.com").trim_start_matches('.');
        if !(domain == "youtube.com" || domain.ends_with(".youtube.com"))
            || [c.name(), c.value()].iter().any(|v| v.contains(['\t', '\r', '\n']))
        {
            continue;
        }
        let secure = if c.secure().unwrap_or(false) { "TRUE" } else { "FALSE" };
        let expires = c.expires_datetime().map(|t| t.unix_timestamp()).unwrap_or(0);
        out.push_str(&format!(
            ".{domain}\tTRUE\t{}\t{secure}\t{expires}\t{}\t{}\n",
            c.path().unwrap_or("/"),
            c.name(),
            c.value()
        ));
    }
    out
}

pub fn resolve(app: &AppHandle, source: &str) -> Result<Session, String> {
    match source {
        "" => Ok(Session::default()),
        "app" => {
            if is_logged_in(&youtube_cookies(app)) {
                keep_alive(app);
            }
            let cookies = youtube_cookies(app);
            if !is_logged_in(&cookies) {
                return Err("SESSION_REQUISE".into());
            }
            static N: AtomicU64 = AtomicU64::new(0);
            let dir = session_dir();
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let file = dir.join(format!("{}-{}.txt", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
            let session = Session {
                args: vec!["--cookies".into(), file.to_string_lossy().into_owned()],
                file: Some(file.clone()),
            };
            std::fs::write(&file, netscape(&cookies)).map_err(|e| e.to_string())?;
            Ok(session)
        }
        browser => {
            // Navigateurs dérivés de Firefox : yt-dlp les lit si on donne le profil.
            let spec = match firefox_like(browser) {
                Some(profile) => format!("firefox:{}", profile.display()),
                // yt-dlp ne gère pas les profils d'Opera : il cherche la clé au mauvais endroit.
                None => match chromium_like(browser).and_then(|(_, p)| p).filter(|_| browser != "opera") {
                    Some(profile) => format!("{browser}:{}", profile.display()),
                    None => browser.to_string(),
                },
            };
            Ok(Session { args: vec!["--cookies-from-browser".into(), spec], file: None })
        }
    }
}

// --------------------------------------------------------------------------- navigateurs

/// Ordre d'essai.
const BROWSERS: [&str; 10] =
    ["zen", "chrome", "edge", "brave", "firefox", "opera", "vivaldi", "librewolf", "floorp", "waterfox"];

/// Le fichier contient-il ce texte ? Suffit pour savoir si un cookie existe :
/// SQLite garde les noms en clair. Un faux positif coûte juste un essai de plus.
fn contains(file: &Path, text: &[u8]) -> bool {
    std::fs::read(file).map(|b| b.windows(text.len()).any(|w| w == text)).unwrap_or(false)
}

fn firefox_connected(profile: &Path) -> bool {
    ["cookies.sqlite", "cookies.sqlite-wal"].iter().any(|f| contains(&profile.join(f), b"LOGIN_INFO"))
}

/// Profil d'un navigateur de la famille Firefox : de préférence un profil
/// connecté à YouTube, sinon le plus récemment utilisé.
fn firefox_like(id: &str) -> Option<PathBuf> {
    let folder = match id {
        "firefox" => "Mozilla\\Firefox",
        "zen" => "zen",
        "librewolf" => "librewolf",
        "floorp" => "Floorp",
        "waterfox" => "Waterfox",
        _ => return None,
    };
    let mut roots = vec![dirs::config_dir()?.join(folder).join("Profiles")];
    if id == "firefox" {
        // Firefox installé depuis le Microsoft Store.
        let store = "Packages\\Mozilla.Firefox_n80bbvh6b1yt2\\LocalCache\\Roaming\\Mozilla\\Firefox\\Profiles";
        roots.push(dirs::data_local_dir()?.join(store));
    }
    roots
        .iter()
        .filter_map(|r| std::fs::read_dir(r).ok())
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = std::fs::metadata(e.path().join("cookies.sqlite")).ok()?;
            Some((firefox_connected(&e.path()), m.modified().ok()?, e.path()))
        })
        .max_by_key(|(connected, t, _)| (*connected, *t))
        .map(|(_, _, p)| p)
}

/// Navigateur basé sur Chromium : dossier de données, et profil connecté à
/// YouTube que l'app peut lire. Chrome, Edge et Brave récents chiffrent leurs
/// cookies pour eux seuls (« v20 ») ou verrouillent le fichier : illisibles.
fn chromium_like(id: &str) -> Option<(PathBuf, Option<PathBuf>)> {
    let local = dirs::data_local_dir()?;
    let dir = match id {
        "chrome" => local.join("Google\\Chrome\\User Data"),
        "edge" => local.join("Microsoft\\Edge\\User Data"),
        "brave" => local.join("BraveSoftware\\Brave-Browser\\User Data"),
        "vivaldi" => local.join("Vivaldi\\User Data"),
        "opera" => dirs::config_dir()?.join("Opera Software\\Opera Stable"),
        _ => return None,
    };
    let profile = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| contains(&p.join("Network\\Cookies"), b"LOGIN_INFOv10"));
    Some((dir, profile))
}

/// Navigateurs présents sur ce PC.
pub fn installed_browsers() -> Vec<String> {
    BROWSERS
        .iter()
        .filter(|b| firefox_like(b).is_some() || chromium_like(b).is_some())
        .map(|b| b.to_string())
        .collect()
}

/// Sessions à essayer dans l'ordre : navigateurs connectés à YouTube et
/// lisibles, compte connecté dans l'app, puis sans compte.
#[tauri::command]
pub async fn session_sources(app: AppHandle) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut v: Vec<String> = BROWSERS
            .iter()
            .filter(|b| {
                firefox_like(b).is_some_and(|p| firefox_connected(&p))
                    || chromium_like(b).is_some_and(|(_, p)| p.is_some())
            })
            .map(|b| b.to_string())
            .collect();
        if is_logged_in(&youtube_cookies(&app)) {
            v.push("app".into());
        }
        v.push(String::new());
        v
    })
    .await
    .unwrap_or_else(|_| vec![String::new()])
}

// --------------------------------------------------------------------------- connexion

#[tauri::command]
pub async fn youtube_status(app: AppHandle) -> bool {
    tauri::async_runtime::spawn_blocking(move || is_logged_in(&youtube_cookies(&app)))
        .await
        .unwrap_or(false)
}

fn domain(c: &Cookie<'static>) -> String {
    c.domain().unwrap_or("").trim_start_matches('.').to_string()
}

/// `Cookie::domain()` retire un point initial, et WebView2 distingue
/// « .youtube.com » (sous-domaines compris) de « youtube.com ».
fn dotted(c: &Cookie<'static>) -> Cookie<'static> {
    let mut dotted = c.clone();
    dotted.set_domain(format!("..{}", domain(c)));
    dotted
}

/// Efface la session et renvoie ses cookies. WebView2 efface un peu après avoir
/// répondu : attend que ce soit fait.
fn forget(app: &AppHandle) -> Vec<Cookie<'static>> {
    let Some(w) = main_window(app) else { return vec![] };
    let mut cookies = w.cookies().unwrap_or_default();
    cookies.retain(|c| domain(c).ends_with("youtube.com") || domain(c).contains("google."));
    for c in &cookies {
        let _ = w.delete_cookie(dotted(c));
        let _ = w.delete_cookie(c.clone());
    }
    for _ in 0..15 {
        if !is_logged_in(&youtube_cookies(app)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    cookies
}

/// Remet la session d'avant après une connexion abandonnée.
fn restore(app: &AppHandle, cookies: Vec<Cookie<'static>>) {
    while crate::LOST.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(200)); // la fenêtre qui remplacera l'actuelle la recevra
    }
    let Some(w) = main_window(app) else { return };
    if !is_logged_in(&cookies) {
        return;
    }
    forget(app);
    for c in cookies {
        // Ceux-là sont liés à une seule adresse, sans les sous-domaines.
        let one_host = c.name().starts_with("__Host-") || domain(&c).starts_with("accounts.");
        let _ = w.set_cookie(if one_host { c } else { dotted(&c) });
    }
}

#[tauri::command]
pub async fn youtube_logout(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        forget(&app);
        if is_logged_in(&youtube_cookies(&app)) { Err("La déconnexion a échoué.".to_string()) } else { Ok(()) }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn login_title() -> &'static str {
    crate::tr(["Connexion à YouTube", "Sign in to YouTube", "Iniciar sesión en YouTube", "Bei YouTube anmelden", "Entrar no YouTube"])
}

/// Ouvre la page de connexion Google et attend la connexion ou la fermeture.
/// L'app ne voit jamais le mot de passe ; cette fenêtre n'a accès à aucune commande.
#[tauri::command]
pub async fn youtube_login(app: AppHandle) -> Result<bool, String> {
    if let Some(w) = app.get_webview_window("login") {
        let _ = w.set_focus();
        return Err("La fenêtre de connexion est déjà ouverte.".into());
    }
    LOGIN_OPEN.store(true, Ordering::Relaxed);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let before = forget(&app);
        let window = WebviewWindowBuilder::new(&app, "login", WebviewUrl::External(LOGIN_URL.parse().unwrap()))
            .title(login_title())
            .theme(Some(tauri::Theme::Dark)) // la page de Google suit ce thème : pas de blanc avant elle
            .background_color(tauri::window::Color(11, 11, 18, 255))
            .inner_size(540.0, 760.0)
            .center()
            .on_navigation(|u| matches!(u.scheme(), "https" | "about" | "blob" | "data"))
            .on_page_load(|w, p| {
                // Affiche le site réel dans le titre, faute de barre d'adresse.
                let _ = w.set_title(&format!("{} — {}", login_title(), p.url().host_str().unwrap_or("")));
            })
            .build();
        if let Err(e) = window {
            restore(&app, before);
            return Err(e.to_string());
        }
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let ok = is_logged_in(&youtube_cookies(&app));
            let window = app.get_webview_window("login");
            if ok {
                if let Some(w) = window {
                    std::thread::sleep(Duration::from_secs(2));
                    let _ = w.close();
                }
                return Ok(true);
            }
            if window.is_none() {
                restore(&app, before);
                return Ok(false);
            }
        }
    })
    .await;
    LOGIN_OPEN.store(false, Ordering::Relaxed);
    result.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netscape_keeps_only_youtube_and_is_well_formed() {
        let c = |s: &str| Cookie::parse(s.to_string()).unwrap();
        let out = netscape(&[
            c("LOGIN_INFO=abc; Domain=.youtube.com; Path=/; Secure; HttpOnly"),
            c("NID=x; Domain=.google.com; Path=/"),
            c("E=1; Domain=.evilyoutube.com; Path=/"),
        ]);
        assert_eq!(
            out,
            "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tLOGIN_INFO\tabc\n"
        );
    }
}
