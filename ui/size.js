"use strict";

// ---------------------------------------------------------------------------
// Estimation de la taille, selon le format et la qualité choisis
// ---------------------------------------------------------------------------
// `formats` vient de l'analyse, déjà trié par yt-dlp du moins bon au meilleur :
// à critères égaux, le dernier l'emporte. On refait ici le choix de `build_args`.

const VCODECS = [/^av0?1/, /^vp0?9\.0?2/, /^vp0?9/, /^([hx]265|he?vc?)/, /^([hx]264|avc)/, /^vp0?8/, /^(mp4v|h263)/, /^theora/];
const ACODECS = [/^[af]lac/, /^(wav|aiff)/, /^opus/, /^(vorbis|ogg)/, /^aac/, /^mp?4a?/, /^mp3/, /^ac-?4/, /^e-?a?c-?3/, /^ac-?3/, /^dts/];
function codecRank(list, codec) {
  if (codec === "none") return -2;
  const i = codec ? list.findIndex((r) => r.test(codec.toLowerCase())) : -1;
  return i < 0 ? 0 : list.length - i;
}

// Note d'une valeur comme yt-dlp : la plus haute sans dépasser `limit`, sinon la
// plus proche au-dessus.
const NONE = [-10, 0];
const pref = (v, limit) => (v == null ? NONE : limit == null || v <= limit ? [0, v] : [0, -v]);

function pickBest(formats, keys) {
  let best = null, bestKey = null;
  for (const f of formats) {
    const key = keys(f).flat();
    const diff = bestKey ? key.map((x, i) => x - bestKey[i]).find((d) => d !== 0) || 0 : 0;
    if (!best || diff >= 0) { best = f; bestKey = key; }
  }
  return best;
}

function formatBytes(f, duration) {
  return f.size || (f.tbr && duration ? (f.tbr * 1000 / 8) * duration : null);
}

const hasVideo = (f) => f.vcodec !== "none";
const hasAudio = (f) => f.acodec !== "none";

/** Formats que yt-dlp prendra : [vidéo, audio] ou un seul. */
function chosenFormats(formats, o) {
  const none = () => [];
  if (o.mode === "audio") {
    const f = pickBest(formats.filter((f) => !hasVideo(f)), none) || pickBest(formats.filter((f) => hasVideo(f) && hasAudio(f)), none);
    return f ? [f] : [];
  }
  const limit = o.quality === "best" ? null : +o.quality;
  const [vc, ac] = !o.compat ? [null, null] : o.container === "webm" ? ["vp9", "opus"] : ["h264", "m4a"];
  const vl = vc && codecRank(VCODECS, vc), al = ac && codecRank(ACODECS, ac);
  const keys = (f) => [
    [f.preference ?? -1], pref(f.res || 0, limit), pref(f.fps),
    ...(vc ? [pref(codecRank(VCODECS, f.vcodec), vl), pref(codecRank(ACODECS, f.acodec), al)] : []),
  ];
  const video = pickBest(formats.filter(hasVideo), keys);
  if (!video) return [];
  if (hasAudio(video)) return [video];
  const audio = pickBest(formats.filter((f) => !hasVideo(f)), keys);
  return audio ? [video, audio] : [video];
}

// Débits (kb/s) mesurés sur les fichiers convertis.
const CONVERTED = { mp3: 235, m4a: 380, opus: 128, flac: 1100, wav: 1536 };
/** Débit après conversion, ou null si la piste est gardée telle quelle. */
function convertedRate(o, acodec) {
  const f = o.audioFormat, c = acodec || "";
  if (f === "best" || (f === "opus" && /^opus/.test(c)) || (f === "m4a" && /^(mp4a|aac)/.test(c)) || (f === "mp3" && /^mp3/.test(c))) return null;
  const lossless = f === "flac" || f === "wav";
  return lossless || o.audioQuality === "0" ? CONVERTED[f] : +o.audioQuality;
}

/** Taille en octets d'une vidéo analysée, ou null si le site n'en dit rien. */
function videoBytes(v, o) {
  const chosen = chosenFormats(v.formats, o);
  if (!chosen.length) return null;
  if (o.mode === "audio") {
    const rate = convertedRate(o, chosen[0].acodec);
    if (rate) return v.duration ? (rate * 1000 / 8) * v.duration : null;
  }
  const sizes = chosen.map((f) => formatBytes(f, v.duration));
  return sizes[0] ? sizes.reduce((a, b) => a + (b || 0), 0) : null;
}

// Débits habituels de YouTube (kb/s, son compris), en attendant mieux.
const TYPICAL = { 360: 500, 480: 750, 720: 1400, 1080: 2700, 1440: 7000, 2160: 14000, best: 2700 };
function typicalRate(o) {
  if (o.mode === "audio") return convertedRate(o, "opus") || 130;
  return TYPICAL[o.quality] || TYPICAL.best;
}

/**
 * Taille d'une playlist, dont on ne connaît que les durées. `known` : vidéos
 * analysées pour de vrai (adresse -> analyse) ; leur débit moyen sert aux autres.
 */
function playlistBytes(entries, known, o) {
  let bytes = 0, seconds = 0, sum = 0, count = 0;
  for (const v of known.values()) {
    const b = videoBytes(v, o);
    if (!b) continue;
    sum += b; count++;
    if (v.duration) { bytes += b; seconds += v.duration; }
  }
  const rate = seconds ? bytes / seconds : (typicalRate(o) * 1000) / 8;
  let total = 0;
  const seen = new Set();
  for (const e of entries) {
    const key = `${e.item || ""} ${e.url}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const v = known.get(e.url);
    const exact = v && videoBytes(v, o);
    if (exact) total += exact;
    else if (e.duration) total += rate * e.duration;
    else if (count) total += sum / count;
  }
  return total || null;
}

/** Quelques vidéos réparties dans la playlist, à analyser pour affiner. */
function sampleEntries(entries, n = 5) {
  // `item` : son adresse est celle de toute la page, l'analyser n'apprend rien.
  const list = [...new Map(entries.filter((e) => !e.item).map((e) => [e.url, e])).values()];
  if (list.length <= n) return list;
  return Array.from({ length: n }, (_, i) => list[Math.floor(((i + 0.5) * list.length) / n)]);
}

if (typeof module !== "undefined") module.exports = { videoBytes, playlistBytes, chosenFormats, sampleEntries };
