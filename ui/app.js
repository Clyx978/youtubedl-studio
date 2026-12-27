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
  plSubfolder: true, plNumber: true, onlyVideo: false,
};
const stored = safeParse(localStorage.getItem("ytdl-settings"));
// Avant la 1.2.0, la session était à choisir à la main : passe en automatique.
if (!stored.settingsVersion) delete stored.cookiesBrowser;
const settings = Object.assign({}, DEFAULTS, stored);
lang = LANGS.includes(settings.lang) ? settings.lang : systemLang();
const defaultSubs = () => ({ en: "en", pt: "pt,pt-BR,en" }[lang] || `${lang},en`);
settings.subLangs ||= defaultSubs();
collectStatic(); translateStatic();
function save() { store("ytdl-settings", settings); }
/** Stockage plein : l'app oublie, mais marche quand même. */
function store(key, value) { try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* plein */ } }
function safeParse(s) { try { return JSON.parse(s) || {}; } catch { return {}; } }

// ---------------------------------------------------------------------------
// État
// ---------------------------------------------------------------------------
let info = null;          // résultat de l'analyse
let selected = new Set(); // index sélectionnés (playlist)
let touched = false;      // sélection modifiée à la main : ne plus la recalculer
let filter = "";
let known = new Map();    // playlist : vidéos analysées pour estimer la taille
let sampling = false;
let lastError = null;     // erreur affichée dans l'aperçu
const jobs = new Map();   // id -> job
let lastClip = "";        // dernier lien du presse-papiers utilisé ou proposé : ne pas le proposer encore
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
// Mots à chercher sur YouTube, et pas un lien mal écrit (« youtu.be/… », « htp://… ») ni un texte copié par erreur.
const isSearch = (s) => s.length <= 200 && !/\n|:\/\/|^https?:|^www\.|^\S+\.[a-z]{2,}\/\S*$|youtu(\.be|be\.com)(\/|$)|[?&](v|list)=/i.test(s);
// Numéro d'une vidéo YouTube, quelle que soit la forme de son lien.
const videoId = (url) => /^https?:\/\/(?:(?:www|m|music)\.)?(?:youtube\.com\/(?:watch\?(?:.*&)?v=|shorts\/|live\/)|youtu\.be\/)([\w-]{11})(?![\w-])/i.exec(url)?.[1];
// Lien vers une vidéo et une liste à la fois : la vidéo seule.
const onlyVideo = (url) => (/[?&]list=/.test(url) && videoId(url) ? `https://www.youtube.com/watch?v=${videoId(url)}` : "");
// « Mix » : des centaines de vidéos que YouTube ajoute tout seul au lien. (RDCLAK : une vraie playlist de YouTube Music.)
const MIX = /[?&]list=RD(?!CLAK)/;
/** La case « Seulement cette vidéo » ne sert que pour ces liens. Un mix : toujours la vidéo seule. */
const inPlaylist = (url) => !!onlyVideo(url) && !MIX.test(url);
const showOnly = () => $("#only-row").classList.toggle("hidden", !inPlaylist(urlInput.value.trim()));
const uid = () => Math.random().toString(36).slice(2, 10) + Date.now().toString(36);

// Adresse d'image sans caractère qui permettrait de sortir de url('…').
const thumb = (u) => (/^https?:/i.test(u || "") ? esc(String(u).replace(/['"()\\\s<>]/g, (c) => "%" + c.charCodeAt(0).toString(16).padStart(2, "0"))) : "");

// --- Portée de l'affinage automatique de la taille (anti-SSRF, voir main.rs) ---
// On n'analyse automatiquement quelques entrées d'une playlist (pour affiner la
// taille) que si elles sont du même site que la playlist, et jamais une adresse
// locale évidente. Le moteur Rust le garantit ; ici on reste cohérent : ne pas
// afficher « calcul… » quand rien ne sera réellement analysé.
const GOOGLE = ["youtube.com", "youtu.be", "youtube-nocookie.com", "googlevideo.com", "ytimg.com", "ggpht.com", "google.com"];
const hostOf = (u) => { try { return new URL(u).hostname.replace(/\.$/, "").toLowerCase(); } catch { return ""; } };
const hostIn = (h, s) => h === s || h.endsWith("." + s);
const isGoogleHost = (h) => GOOGLE.some((s) => hostIn(h, s));
const sameSite = (a, b) => {
  const e = hostOf(a), o = hostOf(b);
  return !!e && !!o && ((isGoogleHost(e) && isGoogleHost(o)) || e === o || hostIn(e, o) || hostIn(o, e));
};
// Adresse non routable évidente, en littéral (le moteur vérifie aussi par résolution DNS).
function blockedLiteral(h) {
  if (h.includes(":")) return true; // littéral IPv6 : prudence
  const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(h);
  if (!m) return false;
  const a = +m[1], b = +m[2];
  return a === 0 || a === 10 || a === 127 || a >= 224 || (a === 169 && b === 254)
    || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) || (a === 100 && b >= 64 && b <= 127);
}
// Cette entrée sera-t-elle réellement analysée pour affiner la taille ?
const willRefine = (entryUrl, originUrl) => {
  const e = hostOf(entryUrl);
  return !!e && sameSite(entryUrl, originUrl) && (isGoogleHost(e) || !blockedLiteral(e));
};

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
let toolsMissing = false; // premier lancement, tant que tout n'est pas installé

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
  setupRunning = toolsMissing = true;
  updateCheck++; // une vérification en cours ne vaut plus rien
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
    ready();
  } catch (err) {
    $("#setup-error").textContent = blocked ? err : `${Lmsg(err)}\n\n${L("Vérifiez votre connexion internet puis réessayez.")}`;
    $("#setup-error").classList.remove("hidden");
    $("#setup-retry").classList.remove("hidden");
  }
  setupRunning = false;
  refreshTools().then(lookForUpdates);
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

function ready() {
  toolsMissing = false;
  $("#setup").classList.add("hidden");
  toast(L("Tout est prêt ! Collez un lien pour commencer."), "ok");
  if (isUrl(urlInput.value)) analyze(); // lien collé pendant l'installation
}

$("#setup-retry").addEventListener("click", async () => {
  const t = await invoke("check_tools");
  if (t.missing.length) runSetup(t.missing);
  else { ready(); refreshTools().then(lookForUpdates); }
});

/** `last` : versions de la dernière fois, avec « … » et sans point vert tant que la vérification n'a pas répondu. */
function renderTools(t, last = false) {
  const set = (id, version, txt, none) => {
    if (last && typeof version !== "string") return;
    const p = $(id); p.className = `pill ${last ? "" : version ? "ok" : "bad"}`; p.innerHTML = `<i></i>${esc(version ? txt : none)}${last ? "…" : ""}`;
  };
  set("#pill-ytdlp", t.ytdlp, `yt-dlp ${t.ytdlp}`, L("{0} introuvable", "yt-dlp"));
  set("#pill-ffmpeg", t.ffmpeg, `ffmpeg ${String(t.ffmpeg).replace(/-.*$/, "")}`, L("{0} introuvable", "ffmpeg"));
  set("#pill-js", t.jsRuntime, `JS${lang === "fr" ? " " : ""}: ${t.jsRuntime}`, L("Pas de runtime JS"));
}

async function refreshTools() {
  const t = await invoke("check_tools");
  renderSession(t.browsers || []);
  if (t.missing && t.missing.length && !setupRunning && $("#setup").classList.contains("hidden")) runSetup(t.missing);
  renderTools(t); store("ytdl-tools", { ytdlp: t.ytdlp, ffmpeg: t.ffmpeg, jsRuntime: t.jsRuntime });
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
/** Silencieuse : sans internet, l'app marche comme d'habitude. Après refreshTools, qui vient de lire les versions. */
async function lookForUpdates() {
  if (setupRunning) return; // ce qui manque n'est pas une mise à jour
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
  await refreshTools();
  lookForUpdates();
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

// Vidéos retirées de YouTube, que la playlist garde : les cocher donnerait des échecs.
const GONE = /^\[(Private|Deleted) video\]$/;
const entryKey = (e) => `${e.item || ""} ${e.url}`;
const FIRST = 500; // une grande chaîne demande près d'une minute : la suite se charge à la demande
const ALL = 20000; // « Tout charger » : borne large (au-delà d'une vraie playlist YouTube) pour ne pas tout garder en mémoire

async function analyze() {
  const url = urlInput.value.trim(), words = isUrl(url) ? "" : url;
  if (!url) { urlInput.focus(); return; }
  if (words && !isSearch(words)) { toast(L("Ce n'est pas un lien valide (il doit commencer par http)."), "err"); return; }
  showOnly();
  const btn = $("#btn-analyze");
  if (url === analyzedUrl && btn.disabled) return; // déjà en cours
  if (toolsMissing) return; // yt-dlp pas encore là : analysé juste après
  const run = ++analysis;
  btn.classList.add("loading"); btn.disabled = true;
  hideClip();
  analyzedUrl = url;
  info = null; lastError = null; known = new Map(); sampling = false; renderPreviewLoading(); updateDownloadBtn();
  try {
    const found = await analyzeWithSession(words ? `ytsearch15:${words}` : ((settings.onlyVideo || MIX.test(url)) && onlyVideo(url)) || url, FIRST);
    if (run !== analysis) return;
    info = { ...found, words };
    touched = false; filter = "";
    renderPreview();
    if (info.kind === "playlist" && !words) refineSize(run);
  } catch (err) {
    if (run === analysis) renderPreviewError(String(err));
  } finally {
    if (run !== analysis) return;
    btn.classList.remove("loading"); btn.disabled = false;
    updateDownloadBtn(); updateAvailability();
  }
}

$("#only-video").checked = settings.onlyVideo;
$("#only-video").addEventListener("change", (e) => {
  settings.onlyVideo = e.target.checked; save();
  if (!analyzedUrl) return; // lien pas encore analysé
  analyzedUrl = ""; // recommencer, même si l'autre analyse n'est pas finie
  analyze();
});

/** Le reste d'une longue liste. Elle reste utilisable pendant ce temps : ne rien perdre de ce qui y a été fait. */
async function loadAll() {
  const run = analysis, old = info;
  let found;
  old.loading = true; renderCounts();
  try { found = await analyzeWithSession(analyzedUrl, ALL); } catch (err) { if (run === analysis) toast(explain(String(err)).text, "err"); }
  if (run !== analysis) return;
  old.loading = false;
  if (found) {
    const line = old.entries[document.activeElement.closest(".pl-item")?.dataset.i];
    const had = new Set(old.entries.map(entryKey)), on = new Set([...selected].map((i) => entryKey(old.entries[i])));
    const most = selected.size > byDefault().size * 0.9; // sinon, l'utilisateur choisit : ne pas cocher la suite
    info = { ...old, entries: found.entries, all: true };
    const rest = byDefault();
    selected = new Set(info.entries.flatMap((e, i) => ((had.has(entryKey(e)) ? on.has(entryKey(e)) : most && rest.has(i)) ? [i] : [])));
    renderPlaylistItems();
    if (line) $(`.pl-item[data-i="${info.entries.findIndex((e) => entryKey(e) === entryKey(line))}"] .check`)?.focus({ preventScroll: true });
  }
  renderCounts();
}

// Une playlist ne donne que les durées : analyser quelques vidéos, l'une après
// l'autre, donne le vrai débit de cette playlist.
async function refineSize(run) {
  // Seulement de vraies entrées du même site que la playlist : un flux hostile
  // (RSS/M3U) ne doit pas faire analyser des URL arbitraires (LAN, métadonnées…).
  const sample = sampleEntries(info.entries.filter((e) => willRefine(e.url, info.url)));
  if (!sample.length) return; // rien à affiner ici : pas de « calcul… », rien n'est contacté
  sampling = true; updateSize();
  for (const e of sample) {
    try {
      // `refineOf` dit au moteur que c'est un affinage auto : il revérifie le site et l'adresse.
      const v = await invoke("analyze", { url: e.url, cookiesBrowser: lastGood || null, refineOf: info.url });
      if (run !== analysis) return;
      if (v.kind === "video") known.set(e.url, v);
    } catch { /* vidéo privée/supprimée, ou entrée hors site : l'estimation reste moins précise */ }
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
  const clip = bytes && info.kind === "video" && ($("#opt-start").value.trim() || $("#opt-end").value.trim());
  // « best » : la piste telle que le site l'envoie, avant sa conversion.
  $("#size-note").textContent = sampling ? ` · ${L("calcul plus précis en cours…")}`
    : clip ? ` · ${L("la vidéo entière est d'abord téléchargée (≈ {0})", fmtBytes(videoBytes(info, { ...settings, audioFormat: "best" })))}` : "";
}

$("#btn-analyze").addEventListener("click", analyze);
urlInput.addEventListener("keydown", (e) => { if (e.key === "Enter") analyze(); });
// Un lien collé remplace l'ancien, au lieu de s'écrire à la suite.
urlInput.addEventListener("paste", (e) => {
  const text = (e.clipboardData?.getData("text") || "").trim();
  if (!isUrl(text)) return;
  e.preventDefault(); urlInput.value = lastClip = text; analyze();
});

// Lien effacé ou modifié : son analyse, ou celle en cours, n'a plus lieu d'être.
urlInput.addEventListener("input", () => {
  showOnly();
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
  if (!isUrl(text) && !isSearch(text)) { toast(L("Ce n'est pas un lien valide (il doit commencer par http)."), "err"); return; }
  urlInput.value = lastClip = text;
  if (isUrl(text)) { analyze(); return; }
  // Des mots : rien ne part sur internet sans Entrée, le presse-papiers peut contenir un mot de passe.
  urlInput.dispatchEvent(new Event("input")); urlInput.focus();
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

const waitText = () => L("L'analyse continue… Une grande playlist ou une connexion lente prend plus de temps.");
function renderPreviewLoading() {
  preview.className = "preview filled";
  preview.innerHTML = `
    <div class="skeleton" role="status">
      <div class="sk" style="width:220px;aspect-ratio:16/9;border-radius:12px"></div>
      <div style="flex:1;display:flex;flex-direction:column;gap:10px;padding-top:4px">
        <div class="sk" style="height:18px;width:85%"></div>
        <div class="sk" style="height:18px;width:60%"></div>
        <div class="sk" style="height:13px;width:35%;margin-top:6px"></div>
        <p class="wait" id="wait">${esc(waitText())}</p>
      </div>
    </div>`;
}

const COOKIES_UNREADABLE = /DPAPI|cookies? database|failed to decrypt|unsupported browser/i;

// Traduit les erreurs fréquentes de yt-dlp. `login` : la connexion peut aider.
function explain(msg) {
  // Sans les liens ni les chemins : un titre ou un dossier « Members Only » passerait pour l'erreur.
  const m = String(msg || "").replace(/https?:\/\/\S+/g, "").replace(/\S*\\[^:\n]*/g, "");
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
  if (/HTTP Error 403/i.test(m)) return { text: L("Le site a refusé le téléchargement. Cliquez sur « Mettre à jour » en haut, puis réessayez."), login: false };
  if (/HTTP Error 429|too many requests/i.test(m)) return { text: L("Ce site reçoit trop de demandes de votre connexion. Attendez quelques minutes, puis réessayez."), login: false };
  if (/in your country|from your location|geo.?restrict/i.test(m)) return { text: L("Cette vidéo n'est pas disponible dans votre pays. Si vous utilisez un VPN, essayez sans."), login: false };
  if (/premieres? (in|will)|live event will begin/i.test(m)) return { text: L("Cette vidéo n'est pas encore diffusée. Réessayez une fois la diffusion terminée."), login: false };
  if (/(video|recording) (is )?(un|not |no longer |isn.t )available|video has been removed|(playlist|channel) does not exist|Incomplete YouTube ID|page: HTTP Error 404/i.test(m)) return { text: L("Vidéo ou playlist introuvable : elle a sans doute été supprimée, ou le lien est incomplet."), login: false };
  return { text: Lmsg(msg), login: false };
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

async function analyzeWithSession(url, first = null) {
  let why;
  const run = analysis;
  for (const source of await sessionChain()) {
    try {
      const r = await invoke("analyze", { url, cookiesBrowser: source || null, first });
      lastGood = source;
      return r;
    } catch (err) {
      if (run !== analysis || !explain(err).login) throw err; // lien changé, vidéo supprimée, pas d'internet… : inutile d'insister
      // Un navigateur illisible n'explique rien si les autres essais échouent autrement.
      if (!why || COOKIES_UNREADABLE.test(why)) why = err;
    }
  }
  throw why;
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

const loginModal = $("#login-modal");
const askLogin = () => loginModal.showModal();
$("#login-cancel").addEventListener("click", () => loginModal.close());
$("#login-go").addEventListener("click", async () => {
  loginModal.close();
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
  if (!info && (analyzedUrl || isUrl(urlInput.value))) analyze();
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
  timer.start(j, 0);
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
      <p><b>${esc(isUrl(analyzedUrl) ? L("Impossible d'analyser ce lien") : L("La recherche a échoué"))}</b></p>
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
    tags.push(`<span class="tag size-now hidden"></span>`, `<span class="tag got hidden" id="got">✓ ${esc(L("Déjà téléchargée"))}</span>`);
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
    markDone();
  } else {
    const title = esc(info.words ? L("Résultats pour « {0} »", info.words) : titleText(info.title));
    preview.innerHTML = `
      <div class="playlist ${info.words ? "search" : ""}">
        <div class="pl-head">
          <div class="thumb" style="background-image:url('${thumb(info.thumbnail)}')"><div class="badge" id="pl-badge"></div></div>
          <div class="vinfo">
            <h3 title="${title}">${title}</h3>
            <div class="meta">${info.uploader ? `<span>${esc(info.uploader)}</span>` : ""}<span id="pl-count"></span><span id="pl-total"></span><span class="size-now"></span></div>
            <div class="pl-more"><button class="btn small" id="pl-all"></button></div>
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
        <div class="pl-opts ${info.words ? "hidden" : ""}">
          <label class="toggle"><input type="checkbox" id="pl-sub" ${settings.plSubfolder ? "checked" : ""}/><span class="track"><span class="knob"></span></span><span>${L("Dossier dédié")}<small>${L("Au nom de la playlist")}</small></span></label>
          <label class="toggle"><input type="checkbox" id="pl-num" ${settings.plNumber ? "checked" : ""}/><span class="track"><span class="knob"></span></span><span>${L("Numéroter")}<small>${L("001 - Titre…")}</small></span></label>
        </div>
      </div>`;
    renderCounts(); renderPlaylistItems();
    $("#pl-all").onclick = loadAll;
    $("#pl-filter").addEventListener("input", (e) => { filter = e.target.value.toLowerCase(); renderPlaylistItems(); });
    const visible = () => info.entries.map((e, i) => i).filter((i) => !filter || info.entries[i].title.toLowerCase().includes(filter));
    $("#sel-all").onclick = () => { touched = true; visible().forEach((i) => selected.add(i)); markDone(); };
    $("#sel-none").onclick = () => { touched = true; visible().forEach((i) => selected.delete(i)); markDone(); };
    $("#sel-invert").onclick = () => { touched = true; visible().forEach((i) => (selected.has(i) ? selected.delete(i) : selected.add(i))); markDone(); };
    $("#pl-sub").onchange = (e) => { settings.plSubfolder = e.target.checked; save(); };
    $("#pl-num").onchange = (e) => { settings.plNumber = e.target.checked; save(); };
  }
}

/** À part : la liste s'allonge sans refaire tout l'aperçu, donc sans perdre le filtre en cours de frappe. */
function renderCounts() {
  const n = info.entries.length, more = n >= FIRST && !info.words && !info.all, b = $("#pl-all");
  const total = info.words || more ? 0 : info.entries.reduce((a, e) => a + (e.duration || 0), 0);
  $("#pl-badge").innerHTML = `${n}<br><small>${n === 1 ? L("vidéo") : L("vidéos")}</small>`;
  $("#pl-count").textContent = more ? L("{0} vidéos chargées", n) : n === 1 ? L("1 vidéo") : L("{0} vidéos", n);
  $("#pl-total").textContent = total ? L("{0} au total", fmtDur(total)) : "";
  b.classList.toggle("hidden", !more); b.disabled = !!info.loading;
  b.textContent = info.loading ? L("Chargement…") : L("Tout charger");
}

function renderPlaylistItems() {
  const list = $("#pl-list");
  if (!list) return;
  const html = [], got = esc(L("Déjà téléchargée"));
  info.entries.forEach((e, i) => {
    if (filter && !e.title.toLowerCase().includes(filter)) return;
    const title = esc(titleText(e.title));
    html.push(`
      <div class="pl-item" data-i="${i}">
        <input type="checkbox" class="check" tabindex="${html.length ? -1 : 0}" aria-labelledby="pl-${i}"/>
        <span class="idx">${i + 1}</span>
        <span class="mini" style="background-image:url('${thumb(e.thumbnail)}')"></span>
        <span class="t" id="pl-${i}" title="${title}"><span>${title}</span><small>${info.words ? esc(e.uploader) : ""} <b class="got">✓ ${got}</b></small></span>
        <span class="d">${fmtDur(e.duration)}</span>
      </div>`);
  });
  list.innerHTML = html.join("") || `<p class="muted" style="padding:14px;text-align:center">${L("Aucun résultat")}</p>`;
  markDone();
}
/** Lignes cochées d'office : ni un résultat de recherche, ni une vidéo retirée de YouTube ou déjà téléchargée. */
const byDefault = () => new Set(info.entries.flatMap((e, i) => (info.words || GONE.test(e.title) || already(e) ? [] : [i])));
/** Coches et « déjà téléchargée » de l'aperçu. Sur place : refaire la liste ferait perdre la ligne en cours au clavier. */
function markDone() {
  if (info?.kind === "video") $("#got").classList.toggle("hidden", !already(info));
  if (info?.kind !== "playlist") return;
  if (!touched) selected = byDefault();
  $$(".pl-item").forEach((item) => {
    const i = +item.dataset.i, on = selected.has(i);
    item.classList.toggle("done", already(info.entries[i]));
    item.classList.toggle("off", !on);
    $(".check", item).checked = on;
  });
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
  touched = true;
  on ? selected.add(i) : selected.delete(i);
  // Cette ligne seulement : refaire la liste la ferait défiler.
  item.classList.toggle("off", !on);
  $(".check", item).checked = on;
  showSelected();
});

// Clavier : Tab entre dans la liste, les flèches changent de ligne, Espace coche.
preview.addEventListener("keydown", (e) => {
  const step = { ArrowDown: "nextElementSibling", ArrowUp: "previousElementSibling" }[e.key];
  const box = step && e.target.closest(".pl-item .check"), to = box && box.closest(".pl-item")[step];
  if (!box) return;
  e.preventDefault();
  if (to) { box.tabIndex = -1; $(".check", to).tabIndex = 0; $(".check", to).focus(); }
});

// ---------------------------------------------------------------------------
// Réglages : liaison avec l'interface
// ---------------------------------------------------------------------------
function bindChips(id, key, after) {
  const box = $(id);
  const paint = () => $$("button", box).forEach((b) => { const on = b.dataset.v === String(settings[key]); b.classList.toggle("active", on); b.setAttribute("aria-pressed", on); });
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
  $$("#mode-seg button").forEach((b) => { b.classList.toggle("active", b.dataset.mode === m); b.setAttribute("aria-pressed", b.dataset.mode === m); });
  $("#video-opts").classList.toggle("hidden", m !== "video");
  $("#audio-opts").classList.toggle("hidden", m !== "audio");
  updateAvailability(); updateDownloadBtn(); markDone();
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
  const n = new Set([...selected].map((i) => entryKey(info.entries[i]))).size; // même vidéo deux fois : une seule
  btn.disabled = n === 0;
  lbl.textContent = !n ? L("Sélectionnez au moins une vidéo")
    : n === 1 ? (audio ? L("Télécharger 1 piste") : L("Télécharger 1 vidéo"))
      : audio ? L("Télécharger {0} pistes", n) : L("Télécharger {0} vidéos", n);
}

function describe(o) {
  const clip = o.sectionStart || o.sectionEnd ? ` · ${o.sectionStart || "0:00"} → ${o.sectionEnd || L("fin")}` : "";
  if (o.mode === "audio") {
    const f = o.audioFormat === "best" ? L("Audio original") : o.audioFormat.toUpperCase();
    const q = ["flac", "wav"].includes(o.audioFormat) ? "" : o.audioQuality === "0" ? ` · ${L("meilleure qualité")}` : ` · ${o.audioQuality} kb/s`;
    return f + q + clip;
  }
  const q = o.quality === "best" ? L("Meilleure qualité") : o.quality === "2160" ? "4K" : o.quality + "p";
  return `${o.container.toUpperCase()} · ${q}${clip}`;
}

function baseRequest() {
  return {
    dest: settings.dest, mode: settings.mode, quality: settings.quality, container: settings.container,
    compat: settings.compat, audioFormat: settings.audioFormat, audioQuality: settings.audioQuality,
    template: settings.template, embedThumbnail: settings.embedThumbnail, embedMetadata: settings.embedMetadata,
    embedChapters: settings.embedChapters, subtitles: settings.subtitles, subLangs: settings.subLangs.trim() || defaultSubs(),
    sponsorblock: settings.sponsorblock, cookiesBrowser: settings.cookiesBrowser, rateLimit: parseRate(settings.rateLimit),
    fragments: +settings.fragments || 1, keepMtime: settings.keepMtime,
    sectionStart: "", sectionEnd: "", subfolder: null, index: null, item: null, placed: "",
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
  const add = [];
  if (info.kind === "video") {
    add.push({ title: info.title, duration: info.duration, thumb: info.thumbnail, req: { ...base, url: info.url, sectionStart: start, sectionEnd: end } });
  } else {
    const seen = new Set();
    [...selected].sort((a, b) => a - b).forEach((i) => {
      const e = info.entries[i];
      const key = entryKey(e);
      if (seen.has(key)) return; // même vidéo deux fois dans la playlist
      seen.add(key);
      add.push({
        title: e.title, duration: e.duration, thumb: e.thumbnail,
        req: { ...base, url: e.url, item: e.item || null, subfolder: settings.plSubfolder && !info.words ? info.title : null, index: settings.plNumber && !info.words ? i + 1 : null },
      });
    });
  }
  enqueue(add);
});

/** Ajoute à la file, sauf ce qui y attend déjà : double-clic, ou reprise d'un lien remis depuis. */
function enqueue(list) {
  const same = (q) => JSON.stringify({ ...q, id: 0, cookiesBrowser: 0, placed: 0 });
  const waiting = new Set([...jobs.values()].filter((j) => j.status === "queued" || ACTIVE.includes(j.status)).map((j) => same(j.req)));
  const add = list.filter((a) => { const key = same(a.req); return !waiting.has(key) && waiting.add(key); });
  if (!add.length) { toast(L("Déjà dans la file d'attente.")); return; }
  add.forEach((a) => {
    const id = a.id || uid();
    jobs.set(id, { id, title: a.title, duration: a.duration, thumb: a.thumb, mode: a.req.mode, status: "queued", percent: 0, req: { ...a.req, id } });
  });
  toast(add.length > 1 ? L("{0} téléchargements ajoutés à la file", add.length) : L("Ajouté à la file d'attente"), "ok");
  renderQueue(); pump();
}

// ---------------------------------------------------------------------------
// Téléchargements gardés d'un lancement à l'autre
// ---------------------------------------------------------------------------
// Une entrée pour chacun, écrite à l'ajout puis effacée quand il est terminé, annulé ou
// retiré : rien n'est réécrit pendant qu'il avance. Fermer l'app l'annule aussi, mais
// sans `cancelled` : il reste.
const SAVED = "ytdl-job-";
let order = Date.now(); // place dans la file, d'un lancement à l'autre
function saveJob(j) {
  const keep = j.status !== "done" && !j.cancelled;
  // Le stockage est limité (5 millions de caractères) : laisser de la place aux réglages.
  if (keep === !!j.saved || (keep && localStorage.length > 5000)) return;
  j.saved = keep;
  if (keep) { j.order = order++; writeJob(j); }
  else localStorage.removeItem(SAVED + j.id);
}
function writeJob(j) { store(SAVED + j.id, { order: j.order, title: j.title, duration: j.duration, thumb: j.thumb, req: j.req }); }
function removeJob(j) {
  jobs.delete(j.id);
  if (j.failed) invoke("forget_download", { id: j.id }).catch(() => {}); // efface le début gardé pour « Réessayer »
  localStorage.removeItem(SAVED + j.id);
  document.getElementById(`job-${j.id}`)?.remove();
}

// Vidéos déjà téléchargées : « numéro ou adresse + mode », la plus récente à la fin.
const DONE = "ytdl-done", doneList = safeParse(localStorage.getItem(DONE));
const downloaded = new Set(Array.isArray(doneList) ? doneList.filter((k) => typeof k === "string") : []);
const doneKey = (v, mode) => `${videoId(v.url) || `${v.url} ${v.item || ""}`.trim()} ${mode}`;
const already = (v) => downloaded.has(doneKey(v, settings.mode));
function remember(j) {
  // Refait à la main depuis la dernière fois : « Reprendre » n'a plus à le proposer.
  const same = (q) => [doneKey(q, q.mode), q.sectionStart, q.sectionEnd].join();
  leftovers.filter((s) => same(s.req) === same(j.req)).forEach((s) => localStorage.removeItem(s.key));
  leftovers = leftovers.filter((s) => same(s.req) !== same(j.req)); renderLeftovers();
  // Un extrait n'est pas toute la vidéo, et une playlist prise d'un bloc (plus de 2 flux) peut s'allonger.
  if (j.req.sectionStart || j.req.sectionEnd || j.req.placed || j.stream > 2 || /[?&]list=/.test(j.req.url)) return;
  const key = doneKey(j.req, j.mode);
  downloaded.delete(key); downloaded.add(key);
  for (const k of downloaded) { if (downloaded.size <= 10000) break; downloaded.delete(k); }
  store(DONE, [...downloaded]);
  // Cochée à la main, elle le resterait : le prochain « Télécharger » la reprendrait.
  if (info?.kind === "playlist" && j.mode === settings.mode) info.entries.forEach((e, i) => { if (doneKey(e, j.mode) === key) selected.delete(i); });
  markDone();
}

/** Demande relue. Une autre version de l'app a pu l'écrire : ce qui manque ou n'a pas le bon type vient des réglages du moment. */
function savedRequest(q) {
  const req = { ...baseRequest(), url: "" };
  const types = { subfolder: "string", index: "number", item: "number", rateLimit: "string" }; // peuvent être vides
  for (const k in req) {
    const type = types[k] || typeof req[k];
    if (typeof q[k] === type && (type !== "number" || (Number.isInteger(q[k]) && q[k] >= 0))) req[k] = q[k];
  }
  req.rateLimit ??= "";
  return req;
}
/** Ce que la dernière fois a laissé, dans l'ordre. Une entrée illisible est effacée. */
function readSaved() {
  const list = [], as = (type, v, other) => (typeof v === type ? v : other);
  for (const key of Object.keys(localStorage).filter((k) => k.startsWith(SAVED))) {
    const s = safeParse(localStorage.getItem(key)), req = savedRequest(s.req || {});
    if (req.url) list.push({ key, order: as("number", s.order, 0), title: as("string", s.title, ""), duration: as("number", s.duration, null), thumb: as("string", s.thumb, null), req });
    else localStorage.removeItem(key);
  }
  return list.sort((a, b) => a.order - b.order);
}

// Proposés en haut de la file, jamais relancés sans un clic.
let leftovers = readSaved();
function renderLeftovers() {
  const n = leftovers.length;
  $("#resume").classList.toggle("hidden", !n);
  $("#resume-text").textContent = n === 1 ? L("1 téléchargement n'était pas terminé.") : L("{0} téléchargements n'étaient pas terminés.", n);
}
function takeLeftovers() {
  const list = leftovers;
  list.forEach((s) => localStorage.removeItem(s.key));
  leftovers = []; renderLeftovers();
  return list;
}
$("#resume-go").addEventListener("click", () => enqueue(takeLeftovers()));
$("#resume-forget").addEventListener("click", takeLeftovers);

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
      j.status = j.cancelled ? "cancelled" : "error"; j.message = j.cancelled ? null : failure(j, String(err)); renderJob(j); pump(); notifyEnd(); updateStats();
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
  if (p.status === "error") { j.failed = true; if (tryNextSession(j, p.message)) return; }
  if (p.status === "done" && j.chain) lastGood = j.chain[j.attempt || 0];
  if (j.status === "starting" && p.status === "downloading") timer.start(j, (p.percent || 0) / 100); // repris là où il avait échoué
  const before = j.status;
  Object.assign(j, {
    status: p.status, speed: p.speed, eta: p.eta, downloaded: p.downloaded, total: p.total,
    stream: p.stream, stage: p.stage, file: p.file || j.file, message: p.status === "error" ? failure(j, p.message) : p.message, resolution: p.resolution,
  });
  // Vidéos d'une playlist déjà rangées : « Réessayer » et « Reprendre » ne les referont pas.
  if (p.placed) { j.req.placed = p.placed; if (j.saved) writeJob(j); }
  // Taille inconnue du site : pas de pourcentage, plutôt que « 0 % » jusqu'à la fin.
  if (p.percent != null || p.status === "downloading") j.percent = p.percent;
  if (before === "downloading" && j.status === before) { drawSoon(j); return; }
  renderJob(j);
  if (ACTIVE.includes(before) && !ACTIVE.includes(j.status)) {
    if (j.status === "done") remember(j);
    pump();
    notifyEnd();
  }
  updateStats();
});

// Avancements : dessinés ensemble, 8 fois par seconde en tout et non pour chaque vidéo. La minuterie ne sert
// qu'au dernier : fenêtre réduite, Windows la ralentit, et la barre des tâches s'arrêterait.
const moved = new Set();
let drawnAt = 0, drawTimer = 0;
function drawSoon(j) {
  moved.add(j);
  if (performance.now() - drawnAt > 120) draw();
  else drawTimer ||= setTimeout(draw, 120);
}
function draw() {
  clearTimeout(drawTimer); drawTimer = 0; drawnAt = performance.now();
  for (const j of moved) if (j.status === "downloading") renderJob(j); // sinon, déjà dessiné
  moved.clear();
  updateStats();
}

/** Une fois la file vide : bilan de ce qui n'a pas encore été annoncé. */
function notifyEnd() {
  const all = [...jobs.values()];
  if (all.some((x) => x.status === "queued" || ACTIVE.includes(x.status))) return;
  const ended = all.filter((x) => !x.told && ["done", "error"].includes(x.status));
  if (!ended.length) return;
  ended.forEach((x) => { x.told = true; });
  const bad = ended.filter((x) => x.status === "error").length, title = titleText(ended[0].title) || ended[0].req.url;
  if (!document.hasFocus()) {
    unseen = bad > 0;
    appWindow?.requestUserAttention(T.window.UserAttentionType.Informational).catch(() => {});
  }
  if (bad) toast(ended.length > 1 ? L("Téléchargements réussis : {0} · en erreur : {1}", ended.length - bad, bad) : L("Échec : {0}", title), "err");
  else toast(ended.length > 1 ? L("Tous les téléchargements sont terminés ✓") : L("Terminé : {0}", title), "ok");
}

function statusText(j) {
  switch (j.status) {
    case "queued": return L("En attente");
    case "starting": return L("Préparation…");
    case "downloading": {
      if (j.stage) return Lmsg(j.stage); // le site ne répond plus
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
      ${["done", "cancelled"].includes(j.status) && j.message ? `<div class="err">${esc(Lmsg(j.message))}</div>` : ""}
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
let timeLeft = null, timerJobs = 0, timerAt = 0;
function updateTimer() {
  const all = [...jobs.values()], left = timer.sample(all, performance.now() / 1000);
  const waiting = all.filter((j) => j.status === "queued" || ACTIVE.includes(j.status)).length;
  // Un seul téléchargement qui se termine ne fait pas sauter l'affichage.
  const changed = waiting > timerJobs || waiting < timerJobs - (+settings.parallel || 1);
  timerJobs = waiting;
  // Fenêtre réduite : un appel par minute, et non par seconde.
  const now = performance.now() / 1000, passed = now - timerAt;
  timerAt = now;
  const next = Math.max(0, timeLeft - passed);
  if (left == null || timeLeft == null || changed || Math.abs(left - next) > left / 3) timeLeft = left;
  else timeLeft = next + (left - next) * (1 - 0.9 ** passed);
  $("#overall-time").textContent = timeLeft == null ? "" : ` · ${L("{0} restantes", fmtDur(Math.max(1, timeLeft)))}`;
}
setInterval(updateTimer, 1000);

function updateStats() {
  const all = [...jobs.values()];
  const c = (s) => all.filter((j) => (Array.isArray(s) ? s.includes(j.status) : j.status === s)).length;
  const active = c(ACTIVE), queued = c("queued"), done = c("done"), err = c("error");
  all.forEach(saveJob);
  $("#btn-retry-all").classList.toggle("hidden", !err);
  const parts = [];
  if (active) parts.push(L("{0} en cours", active));
  if (queued) parts.push(L("{0} en attente", queued));
  if (done) parts.push(done > 1 ? L("{0} terminés", done) : L("{0} terminé", done));
  if (err) parts.push(L("{0} en erreur", err));
  $("#queue-stats").textContent = parts.join(" · ") || L("Aucun téléchargement");

  // Progression globale quand plusieurs téléchargements
  const batch = all.filter((j) => j.status !== "cancelled");
  const percent = (list) => list.reduce((a, j) => a + (["done", "error"].includes(j.status) ? 100 : j.status === "processing" || j.stream === 2 ? 99 : Math.min(99, j.percent || 0)), 0) / list.length;
  const show = batch.length > 1 && (active || queued);
  $("#overall").classList.toggle("hidden", !show);
  if (show) {
    const pct = percent(batch);
    $("#overall-bar").style.width = `${pct}%`;
    $("#overall-txt").textContent = `${c(["done", "error"])} / ${batch.length} · ${pct.toFixed(0)}${lang === "en" ? "" : " "}%`;
  }
  document.title = active ? `(${active}) YoutubeDL Studio` : "YoutubeDL Studio";
  // Sans les téléchargements d'avant, déjà annoncés : sinon le dernier ajouté partirait de 90 %.
  if (active || queued) showTaskbar("normal", Math.round(percent(batch.filter((j) => !j.told))));
  else unseen ? showTaskbar("error", 100) : showTaskbar("none");
}

// Barre des tâches de Windows : avancement, puis rouge tant que des échecs n'ont pas été vus.
const appWindow = T?.window?.getCurrentWindow();
let taskbar = "none", unseen = false;
function showTaskbar(status, progress) {
  if (taskbar === status + (progress ?? "")) return; // appelé 8 fois par seconde et par vidéo
  taskbar = status + (progress ?? "");
  appWindow?.setProgressBar({ status, progress }).catch(() => {});
}
window.addEventListener("focus", () => { unseen = false; updateStats(); });

$("#queue-list").addEventListener("click", (e) => {
  const b = e.target.closest("[data-act]");
  if (!b) return;
  const j = jobs.get(b.closest(".job").dataset.id);
  // Fin d'un double-clic : la ligne visée est partie, une autre a pris sa place sous la souris. Les clics
  // suivants d'une série passent, sauf pour arrêter un téléchargement ou retirer un échec.
  if (!j || e.detail === 2 || (e.detail > 2 && (b.dataset.act === "cancel" || j.status === "error"))) return;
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
      removeJob(j); jobs.size ? updateStats() : renderQueue();
      break;
    case "play": openPath(j.file, false); break;
    case "reveal": openPath(j.file, true); break;
  }
});

$("#btn-retry-all").addEventListener("click", () => {
  for (const j of jobs.values()) if (j.status === "error") retryJob(j);
  pump();
});
// Fin d'un double-clic, parfois commencé sur un bouton qui vient de disparaître : ne rien perdre.
$("#btn-clear").addEventListener("click", (e) => {
  if (e.detail > 1) return;
  const ended = (...s) => [...jobs.values()].filter((j) => s.includes(j.status));
  const fine = ended("done", "cancelled");
  (fine.length ? fine : ended("error")).forEach(removeJob); // les échecs en dernier : on peut encore les réessayer
  renderQueue();
});
$("#btn-cancel-all").addEventListener("click", (e) => {
  if (e.detail > 1) return;
  for (const j of jobs.values()) {
    if (j.status === "queued") { j.cancelled = true; j.status = "cancelled"; renderJob(j); }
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
renderDest(); renderLeftovers();
// L'affichage s'était arrêté sans l'app. Le moteur a fini ce qui était en cours, et garde le début de ce qui a échoué.
if (window.reopened) {
  leftovers.forEach((s) => { s.id = s.key.slice(SAVED.length); });
  leftovers.filter((s) => window.reopened.includes(s.id)).forEach((s) => remember({ req: s.req, mode: s.req.mode }));
  toast(L("L'affichage s'était arrêté : l'app l'a rouvert."));
}
renderTools(safeParse(localStorage.getItem("ytdl-tools")), true);
refreshAccount().catch(() => {});
refreshTools().catch((e) => toast(Lmsg(e), "err")).then(lookForUpdates);

// Changer de langue garde l'analyse et la file d'attente.
function setLang(code) {
  lang = code;
  translateStatic();
  invoke("set_language", { lang });
  renderSession();
  refreshTools();
  setMode(settings.mode);
  if (info) renderPreview(); else if (lastError != null) renderPreviewError(lastError);
  else if ($("#wait")) $("#wait").textContent = waitText();
  for (const j of jobs.values()) { const el = document.getElementById(`job-${j.id}`); if (el) el.dataset.status = ""; }
  renderQueue(); renderLeftovers(); updateDownloadBtn();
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
    case "analyze": return wait(700).then(() => (/list=|^ytsearch/.test(args.url)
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
