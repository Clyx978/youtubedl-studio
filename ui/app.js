"use strict";

// ---------------------------------------------------------------------------
// Pont avec le backend Rust (Tauri). Hors Tauri (aperçu navigateur), on simule.
// ---------------------------------------------------------------------------
const T = window.__TAURI__;
const invoke = T ? T.core.invoke : mockInvoke;
const listen = T ? T.event.listen : (_n, cb) => { mockEmit.handler = cb; return Promise.resolve(() => {}); };

const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];

const ICON = {
  video: '<svg viewBox="0 0 24 24"><rect x="3" y="6" width="13" height="12" rx="2"/><path d="m16 10 5-3v10l-5-3"/></svg>',
  audio: '<svg viewBox="0 0 24 24"><path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/></svg>',
  x: '<svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18"/></svg>',
  folder: '<svg viewBox="0 0 24 24"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>',
  play: '<svg viewBox="0 0 24 24"><path d="M7 5v14l12-7z"/></svg>',
  retry: '<svg viewBox="0 0 24 24"><path d="M20 12a8 8 0 1 1-2.34-5.66M20 4v5h-5"/></svg>',
  trash: '<svg viewBox="0 0 24 24"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/></svg>',
};

// ---------------------------------------------------------------------------
// Réglages persistants
// ---------------------------------------------------------------------------
const DEFAULTS = {
  lang: "", mode: "video", quality: "best", container: "mp4", compat: true,
  audioFormat: "mp3", audioQuality: "0", dest: "",
  embedThumbnail: true, embedMetadata: true, embedChapters: true,
  subtitles: false, subLangs: "", sponsorblock: false, keepMtime: false,
  template: "title", cookiesBrowser: "auto", settingsVersion: 2, rateLimit: "", fragments: 4, parallel: 2,
  plSubfolder: true, plNumber: true,
};
const stored = safeParse(localStorage.getItem("ytdl-settings"));
// Avant la 1.2.0, la session était à choisir à la main : passe en automatique.
if (!stored.settingsVersion) delete stored.cookiesBrowser;
const settings = Object.assign({}, DEFAULTS, stored);
lang = LANGS.includes(settings.lang) ? settings.lang : systemLang();
const defaultSubs = () => ({ en: "en", pt: "pt,pt-BR,en" }[lang] || `${lang},en`);
settings.subLangs ||= defaultSubs();
collectStatic(); translateStatic();
function save() { localStorage.setItem("ytdl-settings", JSON.stringify(settings)); }
function safeParse(s) { try { return JSON.parse(s) || {}; } catch { return {}; } }

// ---------------------------------------------------------------------------
// État
// ---------------------------------------------------------------------------
let info = null;          // résultat de l'analyse
let selected = new Set(); // index sélectionnés (playlist)
let filter = "";
let known = new Map();    // playlist : vidéos analysées pour estimer la taille
let sampling = false;
let lastError = null;     // erreur affichée dans l'aperçu
const jobs = new Map();   // id -> job
let lastClip = "";
let analyzedUrl = "";     // lien de l'aperçu affiché ou en cours

// ---------------------------------------------------------------------------
// Utilitaires
// ---------------------------------------------------------------------------
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
function fmtDur(sec) {
  if (sec == null || isNaN(sec)) return "";
  sec = Math.round(sec);
  const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
  return h ? `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}` : `${m}:${String(s).padStart(2, "0")}`;
}
function fmtBytes(b) {
  if (b == null || isNaN(b)) return "";
  const u = lang === "fr" ? ["o", "Ko", "Mo", "Go", "To"] : ["B", "KB", "MB", "GB", "TB"]; let i = 0;
  while (b >= 1024 && i < u.length - 1) { b /= 1024; i++; }
  return `${decimal(b, b >= 100 || i === 0 ? 0 : 1)} ${u[i]}`;
}
const decimal = (n, digits) => (lang === "en" ? n.toFixed(digits) : n.toFixed(digits).replace(".", ","));
const fmtSpeed = (b) => (b ? `${fmtBytes(b)}/s` : "");
function fmtEta(s) { if (s == null) return ""; return s < 60 ? `${Math.round(s)} s` : fmtDur(s); }
// Un vrai titre ne se traduit pas, même s'il ressemble à un texte de l'app.
const titleText = (t) => (t === "Sans titre" ? L(t) : String(t ?? ""));
const isUrl = (s) => /^https?:\/\/\S+$/i.test((s || "").trim());
const uid = () => Math.random().toString(36).slice(2, 10) + Date.now().toString(36);

// Adresse d'image sans caractère qui permettrait de sortir de url('…').
const thumb = (u) => (/^https?:/i.test(u || "") ? esc(String(u).replace(/['"()\\\s<>]/g, (c) => "%" + c.charCodeAt(0).toString(16).padStart(2, "0"))) : "");

function toast(msg, kind = "") {
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.innerHTML = `<span class="dot"></span><span>${esc(msg)}</span>`;
  $("#toasts").appendChild(el);
  setTimeout(() => { el.classList.add("out"); setTimeout(() => el.remove(), 300); }, kind === "err" ? 6000 : 3500);
}

// ---------------------------------------------------------------------------
// Outils (yt-dlp / ffmpeg)
// ---------------------------------------------------------------------------
// ---------------------------------------------------------------------------
// Premier lancement : téléchargement des composants
// ---------------------------------------------------------------------------
const COMPONENTS = {
  ytdlp: { name: "yt-dlp", desc: "Le moteur de téléchargement", size: 25 },
  ffmpeg: { name: "FFmpeg", desc: "Fusion audio/vidéo et conversion", size: 120 },
  deno: { name: "Deno", desc: "Requis par YouTube pour déchiffrer les vidéos", size: 45 },
  app: { name: "YoutubeDL Studio", desc: "L'app se ferme puis se rouvre toute seule", size: 2 },
};
let setupRunning = false;

function showSetup(components, { title, text }) {
  $("#setup-title").textContent = title;
  $("#setup-text").textContent = text;
  $("#setup").classList.remove("hidden");
  ["#setup-error", "#setup-retry", "#setup-close"].forEach((s) => $(s).classList.add("hidden"));
  $("#setup-list").innerHTML = components.map((c) => `
    <div class="setup-item" id="setup-${c}">
      <div class="row"><div><div class="name">${COMPONENTS[c].name}</div><div class="desc">${esc(L(COMPONENTS[c].desc))}</div></div>
      <span class="state">${esc(L("En attente"))} · ~${COMPONENTS[c].size} ${lang === "fr" ? "Mo" : "MB"}</span></div>
      <div class="bar"><span></span></div>
    </div>`).join("");
}

async function runSetup(missing) {
  if (setupRunning) return;
  setupRunning = true;
  updateCheck++; // ce qui manque n'est pas une mise à jour
  showSetup(missing, {
    title: L("Bienvenue dans YoutubeDL Studio"),
    text: L("Dernière étape : l'app télécharge les composants dont elle a besoin. Ça ne se fait qu'une fois."),
  });
  let blocked = false;
  try {
    await invoke("install_tools", { components: missing });
    // Un antivirus peut les effacer aussitôt : ne pas les retélécharger sans fin.
    const left = (await invoke("check_tools")).missing;
    if (left.length) {
      blocked = true;
      throw L("{0} : installé, mais ne se lance pas. Un antivirus l'a peut-être bloqué : autorisez YoutubeDL Studio, puis réessayez.", left.map((c) => COMPONENTS[c].name).join(", "));
    }
    $("#setup").classList.add("hidden");
    toast(L("Tout est prêt ! Collez un lien pour commencer."), "ok");
  } catch (err) {
    $("#setup-error").textContent = blocked ? err : `${Lmsg(err)}\n\n${L("Vérifiez votre connexion internet puis réessayez.")}`;
    $("#setup-error").classList.remove("hidden");
    $("#setup-retry").classList.remove("hidden");
  }
  setupRunning = false;
  refreshTools();
  lookForUpdates();
}

listen("setup-progress", (ev) => {
  const p = ev.payload;
  const el = $(`#setup-${p.component}`);
  if (!el) return;
  el.className = `setup-item ${p.status}`;
  const bar = $(".bar span", el), st = $(".state", el);
  if (p.status === "downloading") {
    const pct = p.total ? (p.downloaded / p.total) * 100 : 0;
    bar.style.width = `${pct}%`;
    st.textContent = p.total ? `${fmtBytes(p.downloaded)} / ${fmtBytes(p.total)}` : fmtBytes(p.downloaded);
  } else if (p.status === "extracting") {
    st.textContent = L("Extraction…");
  } else if (p.status === "done") {
    bar.style.width = "100%"; st.textContent = L("Installé ✓");
  } else if (p.status === "error") {
    st.textContent = L("Échec");
  }
});

$("#setup-retry").addEventListener("click", async () => {
  const t = await invoke("check_tools");
  if (t.missing.length) runSetup(t.missing);
  else { $("#setup").classList.add("hidden"); refreshTools(); lookForUpdates(); }
});

async function refreshTools() {
  const t = await invoke("check_tools");
  renderSession(t.browsers || []);
  if (t.missing && t.missing.length && !setupRunning && $("#setup").classList.contains("hidden")) runSetup(t.missing);
  const set = (id, ok, txt) => { const p = $(id); p.className = `pill ${ok ? "ok" : "bad"}`; p.innerHTML = `<i></i>${esc(txt)}`; };
  set("#pill-ytdlp", !!t.ytdlp, t.ytdlp ? `yt-dlp ${t.ytdlp}` : L("{0} introuvable", "yt-dlp"));
  set("#pill-ffmpeg", !!t.ffmpeg, t.ffmpeg ? `ffmpeg ${t.ffmpeg.replace(/-.*$/, "")}` : L("{0} introuvable", "ffmpeg"));
  set("#pill-js", !!t.jsRuntime, t.jsRuntime ? `JS${lang === "fr" ? " " : ""}: ${t.jsRuntime}` : L("Pas de runtime JS"));
  $("#pill-js").title = L("Runtime JavaScript utilisé par yt-dlp pour YouTube");
  if (t.app) $("#app-version").textContent = ` · v${t.app}`;
  if (t.app) appVersion = t.app;
  renderUpdateBtn();
  if (!settings.dest) { settings.dest = t.defaultDir; save(); renderDest(); }
}

// Mises à jour disponibles, cherchées au lancement : un point sur le bouton.
let appVersion = "", updates = [], updateCheck = 0;
function renderUpdateBtn() {
  $("#update-dot").classList.toggle("hidden", !updates.length);
  $("#btn-update").title = updates.length ? L("Mise à jour disponible : {0}", updates.join(", "))
    : `${appVersion ? `YoutubeDL Studio ${appVersion} — ` : ""}${L("Mettre à jour yt-dlp, FFmpeg, Deno et l'app")}`;
}
/** Silencieuse : sans internet, l'app marche comme d'habitude. */
async function lookForUpdates() {
  const run = ++updateCheck;
  const u = await invoke("check_updates", { withYtdlp: true }).catch(() => null);
  if (!u || run !== updateCheck) return;
  // Une recherche ratée ne prouve pas que la mise à jour connue n'existe plus.
  const before = u.errors.length ? updates : [];
  updates = [
    ...(u.app ? [`YoutubeDL Studio ${u.app}`] : []), ...(u.ytdlp ? [`yt-dlp ${u.ytdlp}`] : []),
    ...u.components.filter((c) => c !== "app").map((c) => COMPONENTS[c].name),
  ];
  if (updates.length < before.length) updates = before;
  renderUpdateBtn();
}

$("#btn-update").addEventListener("click", async (e) => {
  // Un outil en cours d'utilisation ne peut pas être remplacé.
  if ([...jobs.values()].some((j) => j.status === "queued" || ACTIVE.includes(j.status))) {
    toast(L("Attendez la fin des téléchargements pour mettre à jour."), "err"); return;
  }
  const b = e.currentTarget; b.disabled = true;
  toast(L("Recherche des mises à jour…"));
  await updateAll();
  b.disabled = false;
});

async function updateAll() {
  if (setupRunning) return;
  setupRunning = true;
  updateCheck++; // une vérification en cours ne vaut plus rien
  const errors = [];
  let news = false;
  // Installé : à ne plus annoncer, même si la recherche suivante échoue.
  const updated = (name) => { updates = updates.filter((x) => !x.startsWith(name)); };
  await invoke("update_ytdlp").then(
    (out) => { news = /Updated yt-dlp|Successfully installed/i.test(out); updated("yt-dlp"); },
    (err) => errors.push(/^yt-dlp :/.test(err) ? Lmsg(err) : `yt-dlp: ${Lmsg(String(err).trim()).slice(0, 200)}`));
  try {
    const u = await invoke("check_updates", { withYtdlp: false });
    errors.push(...u.errors.map(Lmsg));
    if (u.components.length) {
      news = true;
      showSetup(u.components, { title: L("Mise à jour"), text: u.app ? L("YoutubeDL Studio {0} est disponible. Vos réglages sont conservés.", u.app) : L("L'app met à jour ses composants.") });
      await invoke("install_tools", { components: u.components });
      u.components.filter((c) => c !== "app").forEach((c) => updated(COMPONENTS[c].name));
      if (u.app) return; // l'app se ferme, le Setup la rouvre
      $("#setup").classList.add("hidden");
    }
  } catch (err) { errors.push(Lmsg(err)); }
  setupRunning = false;
  lookForUpdates();
  await refreshTools();
  if (!$("#setup").classList.contains("hidden")) {
    $("#setup-error").textContent = errors.join("\n");
    $("#setup-error").classList.remove("hidden");
    $("#setup-close").classList.remove("hidden");
  } else if (errors.length) toast(L("Mise à jour incomplète : {0}", errors.join(" · ").slice(0, 250)), "err");
  else toast(news ? L("Mise à jour terminée.") : L("Tout est déjà à jour."), "ok");
}
$("#setup-close").addEventListener("click", () => { $("#setup").classList.add("hidden"); refreshTools(); });

// ---------------------------------------------------------------------------
// Analyse
// ---------------------------------------------------------------------------
const urlInput = $("#url");
let analysis = 0; // numéro de la dernière analyse : une réponse plus ancienne est ignorée

async function analyze() {
  const url = urlInput.value.trim();
  if (!url) { urlInput.focus(); return; }
  if (!isUrl(url)) { toast(L("Ce n'est pas un lien valide (il doit commencer par http)."), "err"); return; }
  const btn = $("#btn-analyze");
  const run = ++analysis;
  btn.classList.add("loading"); btn.disabled = true;
  hideClip();
  analyzedUrl = url;
  info = null; lastError = null; known = new Map(); sampling = false; renderPreviewLoading(); updateDownloadBtn();
  try {
    const found = await analyzeWithSession(url);
    if (run !== analysis) return;
    info = found;
    selected = new Set(info.entries.map((_, i) => i));
    filter = "";
    renderPreview();
    if (info.kind === "playlist") refineSize(run);
  } catch (err) {
    if (run === analysis) renderPreviewError(String(err));
  } finally {
    if (run !== analysis) return;
    btn.classList.remove("loading"); btn.disabled = false;
    updateDownloadBtn(); updateAvailability();
  }
}

// Une playlist ne donne que les durées : analyser quelques vidéos, l'une après
// l'autre, donne le vrai débit de cette playlist.
async function refineSize(run) {
  sampling = true; updateSize();
  for (const e of sampleEntries(info.entries)) {
    try {
      const v = await invoke("analyze", { url: e.url, cookiesBrowser: lastGood || null });
      if (run !== analysis) return;
      if (v.kind === "video") known.set(e.url, v);
    } catch { /* vidéo privée ou supprimée : l'estimation reste moins précise */ }
    if (run !== analysis) return;
    updateSize();
  }
  sampling = false; updateSize();
}

function estimateSize() {
  if (!info) return null;
  if (info.kind === "playlist") return playlistBytes([...selected].map((i) => info.entries[i]), known, settings);
  const bytes = videoBytes(info, settings);
  const a = $("#opt-start").value.trim(), b = $("#opt-end").value.trim();
  if (!bytes || !(a || b)) return bytes;
  if (!info.duration || sectionProblem(a, b, info.duration)) return null;
  const end = b ? Math.min(parseTime(b), info.duration) : info.duration;
  return bytes * (end - (a ? parseTime(a) : 0)) / info.duration;
}

function updateSize() {
  const bytes = estimateSize();
  $$(".size-now").forEach((el) => { el.textContent = bytes ? `≈ ${fmtBytes(bytes)}` : ""; });
  $$(".tag.size-now").forEach((el) => el.classList.toggle("hidden", !bytes));
  $("#size-line").classList.toggle("hidden", !bytes);
  $("#size-note").textContent = sampling ? ` · ${L("calcul plus précis en cours…")}` : "";
}

$("#btn-analyze").addEventListener("click", analyze);
urlInput.addEventListener("keydown", (e) => { if (e.key === "Enter") analyze(); });
// Un lien collé remplace l'ancien, au lieu de s'écrire à la suite.
urlInput.addEventListener("paste", (e) => {
  const text = (e.clipboardData?.getData("text") || "").trim();
  if (!isUrl(text)) return;
  e.preventDefault(); urlInput.value = text; analyze();
});

// Lien effacé ou modifié : son analyse, ou celle en cours, n'a plus lieu d'être.
urlInput.addEventListener("input", () => {
  if (!analyzedUrl || urlInput.value.trim() === analyzedUrl) return;
  analysis++; analyzedUrl = "";
  info = null; lastError = null; known = new Map(); selected = new Set(); filter = ""; sampling = false;
  $("#btn-analyze").classList.remove("loading"); $("#btn-analyze").disabled = false;
  preview.className = "preview empty"; preview.replaceChildren(emptyState);
  updateDownloadBtn(); updateAvailability();
});

async function pasteFromClipboard() {
  let text = "";
  try { text = (await invoke("read_clipboard")) || ""; } catch { /* rien */ }
  if (!text) { try { text = await navigator.clipboard.readText(); } catch { /* rien */ } }
  text = text.trim();
  if (!text) { toast(L("Le presse-papiers est vide.")); return; }
  if (!isUrl(text)) { toast(L("Ce n'est pas un lien valide (il doit commencer par http)."), "err"); return; }
  urlInput.value = text;
  analyze();
}
$("#btn-paste").addEventListener("click", pasteFromClipboard);

// Ctrl+V n'importe où (hors champ de saisie) => coller et analyser
document.addEventListener("keydown", (e) => {
  const typing = document.activeElement?.matches("input:not([type=checkbox])");
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "v" && !typing) {
    e.preventDefault(); pasteFromClipboard();
  }
});

// « Actualiser » du menu clic droit viderait la file d'attente.
document.addEventListener("contextmenu", (e) => { if (!e.target.closest("input")) e.preventDefault(); });

// Lien déposé sur la fenêtre : l'utiliser, au lieu de quitter l'app pour ce site.
document.addEventListener("dragover", (e) => e.preventDefault());
document.addEventListener("drop", (e) => {
  e.preventDefault();
  const url = (e.dataTransfer?.getData("text/uri-list") || e.dataTransfer?.getData("text/plain") || "").trim().split(/\s+/)[0];
  if (isUrl(url)) { urlInput.value = url; hideClip(); analyze(); }
});

// Détection d'un lien dans le presse-papiers au retour sur l'app
async function checkClipboard() {
  if (!T) return;
  let text = "";
  try { text = ((await invoke("read_clipboard")) || "").trim(); } catch { return; }
  if (!isUrl(text) || text === lastClip || text === urlInput.value.trim()) return;
  if (!/youtu\.?be|youtube\.com|music\.youtube/i.test(text)) return;
  lastClip = text;
  $("#clip-url").textContent = text;
  $("#clip-banner").classList.remove("hidden");
}
function hideClip() { $("#clip-banner").classList.add("hidden"); }
window.addEventListener("focus", checkClipboard);
$("#clip-use").addEventListener("click", () => { urlInput.value = lastClip; hideClip(); analyze(); });
$("#clip-dismiss").addEventListener("click", hideClip);

// ---------------------------------------------------------------------------
// Rendu de l'aperçu
// ---------------------------------------------------------------------------
const preview = $("#preview");
const emptyState = preview.firstElementChild;

function renderPreviewLoading() {
  preview.className = "preview filled";
  preview.innerHTML = `
    <div class="skeleton">
      <div class="sk" style="width:220px;aspect-ratio:16/9;border-radius:12px"></div>
      <div style="flex:1;display:flex;flex-direction:column;gap:10px;padding-top:4px">
        <div class="sk" style="height:18px;width:85%"></div>
        <div class="sk" style="height:18px;width:60%"></div>
        <div class="sk" style="height:13px;width:35%;margin-top:6px"></div>
      </div>
    </div>`;
}

const COOKIES_UNREADABLE = /DPAPI|cookies? database|failed to decrypt|unsupported browser/i;

// Traduit les erreurs fréquentes de yt-dlp. `login` : la connexion peut aider.
function explain(msg) {
  const m = String(msg || "");
  if (/SESSION_REQUISE/.test(m)) return { text: L("Votre session YouTube n'est plus active. Reconnectez-vous pour continuer."), login: true };
  if (/not a bot/i.test(m)) {
    return settings.cookiesBrowser && !(settings.cookiesBrowser === "auto" && !loggedIn)
      ? { text: L("YouTube bloque encore votre connexion internet malgré la session choisie. Reconnectez-vous, coupez votre VPN si vous en avez un, ou réessayez plus tard."), login: true }
      : { text: L("YouTube demande de se connecter pour vérifier que vous n'êtes pas un robot, et l'app n'a pas trouvé de navigateur connecté à YouTube qui fonctionne. Connectez-vous, puis l'app réessaiera toute seule. Couper un VPN ou attendre quelques heures peut aussi suffire."), login: true };
  }
  if (COOKIES_UNREADABLE.test(m)) return { text: L("Windows empêche de lire la session de ce navigateur. Connectez-vous plutôt directement dans l'app."), login: true };
  if (/confirm your age|age.restricted/i.test(m)) return { text: L("Cette vidéo a une limite d'âge : YouTube demande un compte connecté."), login: true };
  if (/private video|video is private/i.test(m)) return { text: L("Cette vidéo est privée : il faut un compte qui y a accès."), login: true };
  if (/members.only|join this channel to get access/i.test(m)) return { text: L("Cette vidéo est réservée aux membres de la chaîne : il faut un compte abonné."), login: true };
  if (/rate.limited by YouTube/i.test(m)) return { text: L("YouTube limite votre connexion après beaucoup de téléchargements. Attendez environ une heure, puis réessayez."), login: false };
  if (/getaddrinfo failed|failed to resolve|network is unreachable/i.test(m)) return { text: L("Pas de connexion internet. Vérifiez-la, puis réessayez."), login: false };
  if (/no space left/i.test(m)) return { text: L("Le disque est plein. Libérez de la place, puis réessayez."), login: false };
  if (/HTTP Error 403/i.test(m)) return { text: L("YouTube a refusé le téléchargement. Cliquez sur « Mettre à jour » en haut, puis réessayez."), login: false };
  return { text: Lmsg(m), login: false };
}

// ---------------------------------------------------------------------------
// Session YouTube
// ---------------------------------------------------------------------------
const BROWSERS = { firefox: "Firefox", zen: "Zen", librewolf: "LibreWolf", floorp: "Floorp", waterfox: "Waterfox", chrome: "Chrome", edge: "Edge", brave: "Brave", vivaldi: "Vivaldi", opera: "Opera" };
const CHROMIUM = ["chrome", "edge", "brave", "vivaldi", "opera"];
let loggedIn = false;
let lastGood = null; // dernière session qui a fonctionné, essayée en premier

// Sessions à essayer dans l'ordre. En automatique : navigateurs connectés à
// YouTube, puis compte de l'app, puis sans compte.
async function sessionChain() {
  if (settings.cookiesBrowser !== "auto") return [settings.cookiesBrowser];
  const list = (await invoke("session_sources")) || [""];
  return list.includes(lastGood) ? [lastGood, ...list.filter((s) => s !== lastGood)] : list;
}

async function analyzeWithSession(url) {
  let first;
  for (const source of await sessionChain()) {
    try {
      const r = await invoke("analyze", { url, cookiesBrowser: source || null });
      lastGood = source;
      return r;
    } catch (err) {
      if (!explain(err).login) throw err; // vidéo supprimée, pas d'internet… : inutile d'insister
      // Un navigateur illisible n'explique rien si les autres essais échouent autrement.
      if (!first || COOKIES_UNREADABLE.test(first)) first = err;
    }
  }
  throw first;
}

function renderSession(browsers) {
  if (browsers) renderSession.list = browsers;
  const list = renderSession.list || [];
  const opts = [["auto", L("Automatique (conseillé)")], ["", L("Aucune")], ["app", loggedIn ? L("Compte connecté dans l'app") : L("Compte de l'app (à connecter)")],
    ...list.map((b) => [b, (BROWSERS[b] || b) + (CHROMIUM.includes(b) ? ` ${L("(souvent bloqué par Windows)")}` : "")])];
  if (renderSession.list && !opts.some(([v]) => v === settings.cookiesBrowser)) { settings.cookiesBrowser = "auto"; save(); }
  const sel = $("#opt-cookies");
  sel.innerHTML = opts.map(([v, t]) => `<option value="${esc(v)}">${esc(t)}</option>`).join("");
  sel.value = settings.cookiesBrowser;
  $("#btn-account").textContent = loggedIn ? L("YouTube : se déconnecter") : L("Se connecter à YouTube");
}

async function refreshAccount() {
  loggedIn = !!(await invoke("youtube_status"));
  renderSession();
}

const askLogin = () => $("#login-modal").classList.remove("hidden");
$("#login-cancel").addEventListener("click", () => $("#login-modal").classList.add("hidden"));
$("#login-go").addEventListener("click", async () => {
  $("#login-modal").classList.add("hidden");
  let ok = false;
  try { ok = await invoke("youtube_login"); } catch (err) { toast(Lmsg(err), "err"); return; }
  if (ok) {
    lastGood = "app";
    if (settings.cookiesBrowser !== "app") { settings.cookiesBrowser = "auto"; save(); }
  }
  await refreshAccount();
  if (!ok) { toast(L("Connexion annulée.")); return; }
  toast(L("Connecté à YouTube."), "ok");
  for (const j of jobs.values()) if (j.status === "error" && explain(j.message).login) retryJob(j);
  pump();
  if (!info && isUrl(urlInput.value)) analyze();
});
$("#btn-account").addEventListener("click", async () => {
  if (!loggedIn) { askLogin(); return; }
  try { await invoke("youtube_logout"); } catch (err) { toast(Lmsg(err), "err"); return; }
  if (settings.cookiesBrowser === "app") { settings.cookiesBrowser = "auto"; save(); }
  await refreshAccount();
  toast(L("Déconnecté de YouTube."));
});
document.addEventListener("click", (e) => { if (e.target.closest("[data-login]")) askLogin(); });

function retryJob(j) {
  timer.forget(j);
  Object.assign(j, { chain: null, attempt: 0, why: null, told: false, cancelled: false, status: "queued", percent: 0, message: null, stream: 0 });
  renderJob(j);
}

function renderPreviewError(msg) {
  lastError = msg;
  const ex = explain(msg);
  preview.className = "preview";
  preview.innerHTML = `
    <div class="empty-state">
      <div class="empty-art" style="background:rgba(248,113,113,.1)"><svg class="err-icon" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M12 8v5M12 16h0"/></svg></div>
      <p><b>${esc(L("Impossible d'analyser ce lien"))}</b></p>
      <p class="muted" style="max-width:460px;user-select:text">${esc(ex.text)}</p>
      ${ex.login ? `<div class="login-actions"><button class="btn primary small" data-login>${esc(L("Se connecter à YouTube"))}</button></div>` : ""}
    </div>`;
}

function renderPreview() {
  if (!info) return;
  preview.className = "preview filled";
  if (info.kind === "video") {
    const top = info.heights[0];
    const tags = [];
    if (top) tags.push(`<span class="tag hl">${esc(L("Jusqu'à {0}", top >= 4320 ? "8K" : top >= 2160 ? "4K" : top + "p"))}</span>`);
    tags.push(`<span class="tag size-now hidden"></span>`);
    preview.innerHTML = `
      <div class="video-card">
        <div class="thumb" style="background-image:url('${thumb(info.thumbnail)}')">
          ${info.duration ? `<span class="dur">${fmtDur(info.duration)}</span>` : ""}
        </div>
        <div class="vinfo">
          <h3 title="${esc(titleText(info.title))}">${esc(titleText(info.title))}</h3>
          <div class="meta">${info.uploader ? `<span>${esc(info.uploader)}</span>` : ""}${info.duration ? `<span>${fmtDur(info.duration)}</span>` : ""}</div>
          <div class="tags">${tags.join("")}</div>
        </div>
      </div>`;
  } else {
    const total = info.entries.reduce((a, e) => a + (e.duration || 0), 0);
    preview.innerHTML = `
      <div class="playlist">
        <div class="pl-head">
          <div class="thumb" style="background-image:url('${thumb(info.thumbnail)}')"><div class="badge">${info.entries.length}<br><small>${L("vidéos")}</small></div></div>
          <div class="vinfo">
            <h3 title="${esc(titleText(info.title))}">${esc(titleText(info.title))}</h3>
            <div class="meta">${info.uploader ? `<span>${esc(info.uploader)}</span>` : ""}<span>${L("{0} vidéos", info.entries.length)}</span>${total ? `<span>${L("{0} au total", fmtDur(total))}</span>` : ""}<span class="size-now"></span></div>
          </div>
        </div>
        <div class="pl-tools">
          <span class="sel-count" id="sel-count"></span>
          <input type="search" id="pl-filter" placeholder="${esc(L("Filtrer…"))}" value="${esc(filter)}" />
          <button class="btn ghost small" id="sel-all">${L("Tout")}</button>
          <button class="btn ghost small" id="sel-none">${L("Aucun")}</button>
          <button class="btn ghost small" id="sel-invert">${L("Inverser")}</button>
        </div>
        <div class="pl-list" id="pl-list"></div>
        <div class="pl-opts">
          <label class="toggle"><input type="checkbox" id="pl-sub" ${settings.plSubfolder ? "checked" : ""}/><span class="track"><span class="knob"></span></span><span>${L("Dossier dédié")}<small>${L("Au nom de la playlist")}</small></span></label>
          <label class="toggle"><input type="checkbox" id="pl-num" ${settings.plNumber ? "checked" : ""}/><span class="track"><span class="knob"></span></span><span>${L("Numéroter")}<small>${L("001 - Titre…")}</small></span></label>
        </div>
      </div>`;
    renderPlaylistItems();
    $("#pl-filter").addEventListener("input", (e) => { filter = e.target.value.toLowerCase(); renderPlaylistItems(); });
    const visible = () => info.entries.map((e, i) => i).filter((i) => !filter || info.entries[i].title.toLowerCase().includes(filter));
    $("#sel-all").onclick = () => { visible().forEach((i) => selected.add(i)); renderPlaylistItems(); };
    $("#sel-none").onclick = () => { visible().forEach((i) => selected.delete(i)); renderPlaylistItems(); };
    $("#sel-invert").onclick = () => { visible().forEach((i) => (selected.has(i) ? selected.delete(i) : selected.add(i))); renderPlaylistItems(); };
    $("#pl-sub").onchange = (e) => { settings.plSubfolder = e.target.checked; save(); };
    $("#pl-num").onchange = (e) => { settings.plNumber = e.target.checked; save(); };
  }
}

function renderPlaylistItems() {
  const list = $("#pl-list");
  if (!list) return;
  const html = [];
  info.entries.forEach((e, i) => {
    if (filter && !e.title.toLowerCase().includes(filter)) return;
    const on = selected.has(i);
    html.push(`
      <div class="pl-item ${on ? "" : "off"}" data-i="${i}">
        <input type="checkbox" class="check" ${on ? "checked" : ""} tabindex="-1"/>
        <span class="idx">${i + 1}</span>
        <span class="mini" style="background-image:url('${thumb(e.thumbnail)}')"></span>
        <span class="t" title="${esc(titleText(e.title))}">${esc(titleText(e.title))}</span>
        <span class="d">${fmtDur(e.duration)}</span>
      </div>`);
  });
  list.innerHTML = html.join("") || `<p class="muted" style="padding:14px;text-align:center">${L("Aucun résultat")}</p>`;
  showSelected();
}
function showSelected() {
  $("#sel-count").textContent = L("{0} / {1} sélectionnées", selected.size, info.entries.length);
  updateDownloadBtn();
}

preview.addEventListener("click", (e) => {
  const item = e.target.closest(".pl-item");
  if (!item) return;
  const i = +item.dataset.i;
  const on = !selected.has(i);
  on ? selected.add(i) : selected.delete(i);
  // Cette ligne seulement : refaire la liste la ferait défiler.
  item.classList.toggle("off", !on);
  $(".check", item).checked = on;
  showSelected();
});

// ---------------------------------------------------------------------------
// Réglages : liaison avec l'interface
// ---------------------------------------------------------------------------
function bindChips(id, key, after) {
  const box = $(id);
  const paint = () => $$("button", box).forEach((b) => b.classList.toggle("active", b.dataset.v === String(settings[key])));
  box.addEventListener("click", (e) => {
    const b = e.target.closest("button");
    if (!b || b.disabled) return;
    settings[key] = b.dataset.v; save(); paint(); updateSize(); after && after();
  });
  paint();
}
function bindToggle(id, key, after) {
  const el = $(id); el.checked = !!settings[key];
  el.addEventListener("change", () => { settings[key] = el.checked; save(); updateSize(); after && after(); });
}
function bindInput(id, key, num) {
  const el = $(id); el.value = settings[key] ?? "";
  el.addEventListener(el.tagName === "SELECT" ? "change" : "input", () => { settings[key] = num ? +el.value : el.value; save(); if (key === "parallel") pump(); });
}

function setMode(m) {
  settings.mode = m; save();
  $("#mode-seg").classList.toggle("audio", m === "audio");
  $$("#mode-seg button").forEach((b) => b.classList.toggle("active", b.dataset.mode === m));
  $("#video-opts").classList.toggle("hidden", m !== "video");
  $("#audio-opts").classList.toggle("hidden", m !== "audio");
  updateAvailability(); updateDownloadBtn();
}
$$("#mode-seg button").forEach((b) => b.addEventListener("click", () => setMode(b.dataset.mode)));

function updateAvailability() {
  // Qualités vidéo réellement disponibles (vidéo seule analysée)
  const hs = info && info.kind === "video" ? info.heights : null;
  $$("#quality-chips button").forEach((b) => {
    const v = b.dataset.v;
    const na = hs && hs.length && v !== "best" && !hs.some((h) => h >= +v * 0.9);
    b.classList.toggle("na", !!na);
    b.title = na ? L("Pas disponible pour cette vidéo : la meilleure qualité inférieure sera prise") : "";
  });
  // Débit inutile en sans-perte
  const lossless = ["flac", "wav"].includes(settings.audioFormat);
  $("#aq-chips").closest(".field").classList.toggle("disabled", lossless);
  // Sous-titres : vidéo uniquement
  $("#opt-subs").closest(".toggle").style.opacity = settings.mode === "audio" ? ".4" : "";
  $("#sublangs-field").classList.toggle("disabled", !settings.subtitles || settings.mode === "audio");
  // Extrait : seulement pour une vidéo seule
  $("#section-field").classList.toggle("disabled", !!(info && info.kind === "playlist"));
}

const openPath = (path, select) => invoke("open_path", { path, select }).catch((err) => toast(Lmsg(err), "err"));

function renderDest() {
  const el = $("#dest-path");
  // Marques gauche-droite : sinon « D:\\ » s'affiche à l'envers (voir .dest span).
  el.textContent = settings.dest ? `\u200e${settings.dest}\u200e` : "—";
  el.title = settings.dest || "";
}
$("#btn-browse").addEventListener("click", async (e) => {
  const b = e.currentTarget; b.disabled = true; // une seule fenêtre de choix à la fois
  const p = await invoke("pick_folder", { start: settings.dest || null }).catch(() => null);
  b.disabled = false;
  if (p) { settings.dest = p; save(); renderDest(); }
});
$("#btn-open-dest").addEventListener("click", () => settings.dest && openPath(settings.dest, false));

// ---------------------------------------------------------------------------
// Création des téléchargements
// ---------------------------------------------------------------------------
function updateDownloadBtn() {
  updateSize();
  const btn = $("#btn-download"), lbl = $("#download-label");
  if (!info) { btn.disabled = true; lbl.textContent = L("Télécharger"); return; }
  const audio = settings.mode === "audio";
  if (info.kind === "video") {
    btn.disabled = false;
    // Rappelle l'extrait, réglé dans une section qui peut être repliée.
    const a = $("#opt-start").value.trim(), b = $("#opt-end").value.trim();
    lbl.textContent = a || b ? L("Télécharger l'extrait {0} → {1}", a || "0:00", b || L("fin")) : audio ? L("Télécharger l'audio") : L("Télécharger la vidéo");
    return;
  }
  const n = selected.size;
  btn.disabled = n === 0;
  lbl.textContent = !n ? L("Sélectionnez au moins une vidéo")
    : n === 1 ? (audio ? L("Télécharger 1 piste") : L("Télécharger 1 vidéo"))
      : audio ? L("Télécharger {0} pistes", n) : L("Télécharger {0} vidéos", n);
}

function describe(o) {
  if (o.mode === "audio") {
    const f = o.audioFormat === "best" ? L("Audio original") : o.audioFormat.toUpperCase();
    const q = ["flac", "wav"].includes(o.audioFormat) ? "" : o.audioQuality === "0" ? ` · ${L("meilleure qualité")}` : ` · ${o.audioQuality} kb/s`;
    return f + q;
  }
  const q = o.quality === "best" ? L("Meilleure qualité") : o.quality === "2160" ? "4K" : o.quality + "p";
  return `${o.container.toUpperCase()} · ${q}`;
}

function baseRequest() {
  return {
    dest: settings.dest, mode: settings.mode, quality: settings.quality, container: settings.container,
    compat: settings.compat, audioFormat: settings.audioFormat, audioQuality: settings.audioQuality,
    template: settings.template, embedThumbnail: settings.embedThumbnail, embedMetadata: settings.embedMetadata,
    embedChapters: settings.embedChapters, subtitles: settings.subtitles, subLangs: settings.subLangs.trim() || defaultSubs(),
    sponsorblock: settings.sponsorblock, cookiesBrowser: settings.cookiesBrowser, rateLimit: parseRate(settings.rateLimit),
    fragments: +settings.fragments || 1, keepMtime: settings.keepMtime,
    sectionStart: "", sectionEnd: "", subfolder: null, index: null, item: null,
  };
}

// « 5 Mo/s », « 5MB » ou « 2,5M » -> « 5M », la forme de yt-dlp ; null si illisible.
// L'unité est obligatoire : « 5 » voudrait dire 5 octets par seconde.
function parseRate(s) {
  if (!s.trim()) return "";
  const m = s.trim().match(/^(\d+(?:[.,]\d+)?)\s*([kmg])(?:i?[bo])?(?:\/s)?$/i);
  return m && parseFloat(m[1].replace(",", ".")) > 0 ? m[1].replace(",", ".") + m[2].toUpperCase() : null;
}

// Secondes depuis « 90 », « 1:30 » ou « 1:02:03 » ; null si illisible (comme trim.rs).
function parseTime(s) {
  s = s.replaceAll(",", ".");
  if (!/^\d+(\.\d+)?(:\d+(\.\d+)?){0,2}$/.test(s)) return null;
  return s.split(":").reduce((a, p) => a * 60 + parseFloat(p), 0);
}
function sectionProblem(start, end, duration) {
  const a = start ? parseTime(start) : 0, b = end ? parseTime(end) : null;
  if (a === null || (end && b === null)) return L("Extrait : écrivez les temps comme 1:30 ou 1:02:03.");
  if (b !== null && b <= a) return L("Extrait : la fin doit être après le début.");
  if (duration && a >= duration) return L("Extrait : la vidéo ne dure que {0}.", fmtDur(duration));
  return "";
}

$("#btn-download").addEventListener("click", () => {
  if (!info) return;
  if (!settings.dest) { toast(L("Choisissez d'abord un dossier de destination."), "err"); return; }
  const start = $("#opt-start").value.trim(), end = $("#opt-end").value.trim();
  const problem = info.kind === "video" && sectionProblem(start, end, info.duration);
  if (problem) { toast(problem, "err"); return; }
  const base = baseRequest();
  if (base.rateLimit === null) { toast(L("Limite de vitesse illisible : écrivez par exemple 5M ou 500K."), "err"); return; }
  let add = [];
  if (info.kind === "video") {
    add.push({ title: info.title, duration: info.duration, thumb: info.thumbnail, req: { ...base, url: info.url, sectionStart: start, sectionEnd: end } });
  } else {
    const seen = new Set();
    [...selected].sort((a, b) => a - b).forEach((i) => {
      const e = info.entries[i];
      const key = `${e.item || ""} ${e.url}`;
      if (seen.has(key)) return; // même vidéo deux fois dans la playlist
      seen.add(key);
      add.push({
        title: e.title, duration: e.duration, thumb: e.thumbnail,
        req: { ...base, url: e.url, item: e.item || null, subfolder: settings.plSubfolder ? info.title : null, index: settings.plNumber ? i + 1 : null },
      });
    });
  }
  // Double-clic : ne pas télécharger deux fois la même chose.
  const same = (q) => JSON.stringify({ ...q, id: 0, cookiesBrowser: 0 });
  const waiting = new Set([...jobs.values()].filter((j) => j.status === "queued" || ACTIVE.includes(j.status)).map((j) => same(j.req)));
  add = add.filter((a) => !waiting.has(same(a.req)));
  if (!add.length) { toast(L("Déjà dans la file d'attente.")); return; }
  add.forEach((a) => {
    const id = uid();
    jobs.set(id, { id, title: a.title, duration: a.duration, thumb: a.thumb, mode: settings.mode, status: "queued", percent: 0, req: { ...a.req, id } });
  });
  toast(add.length > 1 ? L("{0} téléchargements ajoutés à la file", add.length) : L("Ajouté à la file d'attente"), "ok");
  renderQueue(); pump();
});

// ---------------------------------------------------------------------------
// File d'attente
// ---------------------------------------------------------------------------
const ACTIVE = ["starting", "downloading", "processing"];

function pump() {
  const max = +settings.parallel || 1;
  let running = [...jobs.values()].filter((j) => ACTIVE.includes(j.status)).length;
  for (const j of jobs.values()) {
    if (running >= max) break;
    if (j.status !== "queued") continue;
    j.status = "starting"; running++;
    startJob(j).catch((err) => {
      if (tryNextSession(j, String(err))) return;
      j.status = j.cancelled ? "cancelled" : "error"; j.message = failure(j, String(err)); renderJob(j); updateStats(); pump(); notifyEnd();
    });
    renderJob(j);
  }
  updateStats();
}

async function startJob(j) {
  j.chain ||= await sessionChain();
  j.req.cookiesBrowser = j.chain[j.attempt || 0];
  if (j.cancelled) throw "Annulé";
  await invoke("start_download", { job: j.req });
  // Annulé pendant la préparation : le téléchargement n'existait pas encore. S'il
  // vient de démarrer, le moteur enverra « annulé » une fois tout nettoyé.
  if (j.cancelled) await invoke("cancel_download", { id: j.id });
}

// Session refusée : recommence avec la suivante. Faux s'il n'y en a plus.
function tryNextSession(j, message) {
  if (j.cancelled || !j.chain || !explain(message).login) return false;
  // Comme pour l'analyse : un navigateur illisible n'explique rien si la suite échoue autrement.
  if (!j.why || COOKIES_UNREADABLE.test(j.why)) j.why = message;
  if ((j.attempt || 0) + 1 >= j.chain.length) return false;
  j.attempt = (j.attempt || 0) + 1;
  Object.assign(j, { status: "queued", percent: 0, message: null, stream: 0 });
  renderJob(j); pump();
  return true;
}

/** Vraie raison d'un échec : celle de la première session, pas du dernier essai. */
const failure = (j, message) => (j.why && explain(message).login ? j.why : message);

listen("dl-progress", (ev) => {
  const p = ev.payload;
  const j = jobs.get(p.id);
  if (!j) return;
  if (p.status === "error" && tryNextSession(j, p.message)) return;
  const wasActive = ACTIVE.includes(j.status);
  Object.assign(j, {
    status: p.status, speed: p.speed, eta: p.eta, downloaded: p.downloaded, total: p.total,
    stream: p.stream, stage: p.stage, file: p.file || j.file, message: p.status === "error" ? failure(j, p.message) : p.message, resolution: p.resolution,
  });
  // Taille inconnue du site : pas de pourcentage, plutôt que « 0 % » jusqu'à la fin.
  if (p.percent != null || p.status === "downloading") j.percent = p.percent;
  renderJob(j);
  if (wasActive && !ACTIVE.includes(j.status)) {
    pump();
    notifyEnd();
  }
  updateStats();
});

/** Une fois la file vide : bilan de ce qui n'a pas encore été annoncé. */
function notifyEnd() {
  const all = [...jobs.values()];
  if (all.some((x) => x.status === "queued" || ACTIVE.includes(x.status))) return;
  const ended = all.filter((x) => !x.told && ["done", "error"].includes(x.status));
  if (!ended.length) return;
  ended.forEach((x) => { x.told = true; });
  const bad = ended.filter((x) => x.status === "error").length, title = titleText(ended[0].title) || ended[0].req.url;
  if (bad) toast(ended.length > 1 ? L("Téléchargements réussis : {0} · en erreur : {1}", ended.length - bad, bad) : L("Échec : {0}", title), "err");
  else toast(ended.length > 1 ? L("Tous les téléchargements sont terminés ✓") : L("Terminé : {0}", title), "ok");
}

function statusText(j) {
  switch (j.status) {
    case "queued": return L("En attente");
    case "starting": return L("Préparation…");
    case "downloading": {
      const part = j.mode === "video" && j.stream === 2 ? " (audio)" : "";
      return j.percent != null ? `${decimal(j.percent, 1)}${lang === "en" ? "" : " "}%${part}` : L("Téléchargement…");
    }
    case "processing": return j.stage ? Lmsg(j.stage) : L("Traitement…");
    case "done": return L("Terminé");
    case "error": return L("Erreur");
    case "cancelled": return L("Annulé");
    default: return j.status;
  }
}

// Partie qui change pendant le téléchargement.
function jobView(j) {
  let right = "";
  if (j.status === "downloading") {
    const size = j.total ? `${fmtBytes(j.downloaded)} / ${fmtBytes(j.total)}` : fmtBytes(j.downloaded);
    right = [fmtSpeed(j.speed), j.eta != null ? L("{0} restantes", fmtEta(j.eta)) : "", size].filter(Boolean).join(" · ");
  } else if (j.status === "done" && j.total) right = fmtBytes(j.total);

  const pct = ["done", "processing"].includes(j.status) ? 100 : j.percent || 0;
  return { right, pct };
}

function jobHtml(j) {
  const actions = [];
  if (j.status === "done" && j.file) {
    actions.push(`<button class="icon-btn" data-act="play" title="${L("Ouvrir le fichier")}">${ICON.play}</button>`);
    actions.push(`<button class="icon-btn" data-act="reveal" title="${L("Afficher dans le dossier")}">${ICON.folder}</button>`);
  }
  if (j.status === "error" || j.status === "cancelled") actions.push(`<button class="icon-btn" data-act="retry" title="${L("Réessayer")}">${ICON.retry}</button>`);
  if (j.status === "queued" || ACTIVE.includes(j.status)) actions.push(`<button class="icon-btn danger" data-act="cancel" title="${L("Annuler")}">${ICON.x}</button>`);
  else actions.push(`<button class="icon-btn danger" data-act="remove" title="${L("Retirer de la liste")}">${ICON.trash}</button>`);

  const { right, pct } = jobView(j);
  return `
    <div class="jthumb" style="background-image:url('${thumb(j.thumb)}')"><span class="ico">${j.mode === "audio" ? ICON.audio : ICON.video}</span></div>
    <div class="jbody">
      <div class="jtop"><span class="jtitle" title="${esc(titleText(j.title))}">${esc(titleText(j.title) || j.req.url)}</span><span class="jactions">${actions.join("")}</span></div>
      <div class="bar"><span style="width:${pct}%"></span></div>
      <div class="jsub"><span class="st">${esc(statusText(j))}</span><span>${esc(describe(j.req))}${j.mode === "video" && j.status === "done" && j.resolution ? ` · <b>${esc(j.resolution)}</b>` : ""}</span><span class="sp">${esc(right)}</span></div>
      ${j.status === "error" && j.message ? `<div class="err">${esc(explain(j.message).text)}${explain(j.message).login ? `<br><button class="btn small" data-login>${esc(L("Se connecter à YouTube"))}</button>` : ""}</div>` : ""}
      ${j.status === "done" && j.message ? `<div class="err">${esc(Lmsg(j.message))}</div>` : ""}
    </div>`;
}

function renderJob(j) {
  let el = document.getElementById(`job-${j.id}`);
  if (!el) {
    el = document.createElement("div");
    el.id = `job-${j.id}`;
    el.dataset.id = j.id;
    $("#queue-list").appendChild(el);
  }
  el.className = `job ${j.status}`;
  // Mise à jour légère : garde la transition de la barre, et le bouton « Annuler »
  // (recréé sous la souris, il perdrait le clic).
  if (el.dataset.status === j.status && ACTIVE.includes(j.status)) {
    const v = jobView(j);
    $(".bar span", el).style.width = `${v.pct}%`;
    $(".st", el).textContent = statusText(j);
    $(".sp", el).textContent = v.right;
  } else {
    el.innerHTML = jobHtml(j);
  }
  el.dataset.status = j.status;
}

function renderQueue() {
  const list = $("#queue-list");
  if (!jobs.size) {
    list.innerHTML = `<div class="queue-empty"><svg viewBox="0 0 64 64"><path d="M32 10v28m0 0-10-10m10 10 10-10"/><path d="M12 44v6a4 4 0 0 0 4 4h32a4 4 0 0 0 4-4v-6"/></svg><p>${L("Vos téléchargements apparaîtront ici.")}</p></div>`;
  } else {
    $(".queue-empty", list)?.remove();
    jobs.forEach(renderJob);
  }
  updateStats();
}

// Temps restant de toute la file : un compte à rebours, recalé en douceur chaque
// seconde sur la vitesse réelle, et d'un coup quand la file change (ajout, annulation).
const timer = queueTimer();
let timeLeft = null, timerJobs = 0;
function updateTimer() {
  const all = [...jobs.values()], left = timer.sample(all, performance.now() / 1000);
  const waiting = all.filter((j) => j.status === "queued" || ACTIVE.includes(j.status)).length;
  // Un seul téléchargement qui se termine ne fait pas sauter l'affichage.
  const changed = waiting > timerJobs || waiting < timerJobs - (+settings.parallel || 1);
  timerJobs = waiting;
  const next = Math.max(0, timeLeft - 1);
  if (left == null || timeLeft == null || changed || Math.abs(left - next) > left / 3) timeLeft = left;
  else timeLeft = next + (left - next) / 10;
  $("#overall-time").textContent = timeLeft == null ? "" : ` · ${L("{0} restantes", fmtDur(Math.max(1, timeLeft)))}`;
}
setInterval(updateTimer, 1000);

function updateStats() {
  const all = [...jobs.values()];
  const c = (s) => all.filter((j) => (Array.isArray(s) ? s.includes(j.status) : j.status === s)).length;
  const active = c(ACTIVE), queued = c("queued"), done = c("done"), err = c("error");
  const parts = [];
  if (active) parts.push(L("{0} en cours", active));
  if (queued) parts.push(L("{0} en attente", queued));
  if (done) parts.push(done > 1 ? L("{0} terminés", done) : L("{0} terminé", done));
  if (err) parts.push(L("{0} en erreur", err));
  $("#queue-stats").textContent = parts.join(" · ") || L("Aucun téléchargement");

  // Progression globale quand plusieurs téléchargements
  const batch = all.filter((j) => j.status !== "cancelled");
  const show = batch.length > 1 && (active || queued);
  $("#overall").classList.toggle("hidden", !show);
  if (show) {
    const sum = batch.reduce((a, j) => a + (["done", "error"].includes(j.status) ? 100 : j.status === "processing" ? 99 : j.percent || 0), 0);
    const pct = sum / batch.length;
    $("#overall-bar").style.width = `${pct}%`;
    $("#overall-txt").textContent = `${c(["done", "error"])} / ${batch.length} · ${pct.toFixed(0)} %`;
  }
  document.title = active ? `(${active}) YoutubeDL Studio` : "YoutubeDL Studio";
}

$("#queue-list").addEventListener("click", (e) => {
  const b = e.target.closest("[data-act]");
  if (!b) return;
  const j = jobs.get(b.closest(".job").dataset.id);
  if (!j) return;
  switch (b.dataset.act) {
    case "cancel":
      j.cancelled = true;
      if (j.status === "queued") { j.status = "cancelled"; renderJob(j); updateStats(); }
      else invoke("cancel_download", { id: j.id });
      break;
    case "retry":
      retryJob(j); pump();
      break;
    case "remove":
      jobs.delete(j.id); document.getElementById(`job-${j.id}`)?.remove(); renderQueue();
      break;
    case "play": openPath(j.file, false); break;
    case "reveal": openPath(j.file, true); break;
  }
});

$("#btn-clear").addEventListener("click", () => {
  for (const [id, j] of jobs) if (["done", "cancelled", "error"].includes(j.status)) { jobs.delete(id); document.getElementById(`job-${id}`)?.remove(); }
  renderQueue();
});
$("#btn-cancel-all").addEventListener("click", () => {
  for (const j of jobs.values()) {
    if (j.status === "queued") { j.status = "cancelled"; renderJob(j); }
    else if (ACTIVE.includes(j.status)) { j.cancelled = true; invoke("cancel_download", { id: j.id }); }
  }
  updateStats();
});

// ---------------------------------------------------------------------------
// Initialisation
// ---------------------------------------------------------------------------
bindChips("#quality-chips", "quality", updateDownloadBtn);
bindChips("#container-chips", "container");
bindChips("#afmt-chips", "audioFormat", updateAvailability);
bindChips("#aq-chips", "audioQuality");
bindToggle("#opt-compat", "compat");
bindToggle("#opt-thumb", "embedThumbnail");
bindToggle("#opt-meta", "embedMetadata");
bindToggle("#opt-chapters", "embedChapters");
bindToggle("#opt-sponsor", "sponsorblock");
bindToggle("#opt-subs", "subtitles", updateAvailability);
bindToggle("#opt-mtime", "keepMtime");
bindInput("#opt-sublangs", "subLangs");
bindInput("#opt-template", "template");
bindInput("#opt-cookies", "cookiesBrowser");
bindInput("#opt-rate", "rateLimit");
bindInput("#opt-frag", "fragments", true);
bindInput("#opt-parallel", "parallel", true);
["#opt-start", "#opt-end"].forEach((id) => $(id).addEventListener("input", updateDownloadBtn));
setMode(settings.mode);
renderDest();
refreshAccount().catch(() => {});
refreshTools().catch((e) => toast(Lmsg(e), "err"));
lookForUpdates();

// Changer de langue garde l'analyse et la file d'attente.
function setLang(code) {
  lang = code;
  translateStatic();
  invoke("set_language", { lang });
  renderSession();
  refreshTools();
  setMode(settings.mode);
  if (info) renderPreview(); else if (lastError != null) renderPreviewError(lastError);
  for (const j of jobs.values()) { const el = document.getElementById(`job-${j.id}`); if (el) el.dataset.status = ""; }
  renderQueue(); updateDownloadBtn();
}
$("#opt-lang").value = lang;
$("#opt-lang").addEventListener("change", (e) => {
  if (settings.subLangs === defaultSubs()) settings.subLangs = "";
  settings.lang = e.target.value; setLang(settings.lang);
  if (!settings.subLangs) { settings.subLangs = defaultSubs(); $("#opt-sublangs").value = settings.subLangs; }
  save();
});
invoke("set_language", { lang });
urlInput.focus();

// ---------------------------------------------------------------------------
// Simulation pour l'aperçu hors Tauri
// ---------------------------------------------------------------------------
function mockInvoke(cmd, args) {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  switch (cmd) {
    case "check_tools": return Promise.resolve({ ytdlp: "2026.12.12", ffmpeg: "8.1-full_build", jsRuntime: "node", missing: [], defaultDir: "C:\\Users\\vous\\Downloads" });
    case "analyze": return wait(700).then(() => (/list=/.test(args.url)
      ? { kind: "playlist", title: "Ma playlist de démo", uploader: "Une chaîne", thumbnail: "", url: args.url, heights: [], entries: Array.from({ length: 12 }, (_, i) => ({ url: "x" + i, title: `Morceau numéro ${i + 1}`, duration: 180 + i * 7, thumbnail: "" })) }
      : { kind: "video", title: "Une vidéo de démonstration avec un titre assez long pour tester", uploader: "Une chaîne", duration: 754, thumbnail: "", url: args.url, heights: [1080, 720, 480, 360], formats: [{ vcodec: "none", acodec: "mp4a.40.2", size: 12e6 }, { vcodec: "avc1", acodec: "none", res: 720, fps: 30, size: 7e7 }, { vcodec: "avc1", acodec: "none", res: 1080, fps: 30, size: 15e7 }], entries: [] }));
    case "start_download": {
      const id = args.job.id; let p = 0;
      const tick = setInterval(() => {
        p += 7 + Math.random() * 10;
        const ev = p < 100
          ? { id, status: "downloading", percent: p, downloaded: p * 1e6, total: 1e8, speed: 4.2e6, eta: (100 - p) / 4, stream: 1 }
          : { id, status: "done", percent: 100, total: 1e8, file: "C:\\demo.mp4" };
        mockEmit(ev);
        if (p >= 100) clearInterval(tick);
      }, 400);
      return Promise.resolve();
    }
    case "check_updates": return Promise.resolve({ components: ["app"], app: "9.9.9", ytdlp: null, errors: [] });
    default: return Promise.resolve(null);
  }
}
function mockEmit(payload) {
  mockEmit.handler && mockEmit.handler({ payload });
}
