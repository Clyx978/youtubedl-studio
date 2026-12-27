// Extrait « de x à x » : coupe précise du fichier téléchargé.
//
// Une simple copie des flux ne peut couper que sur une image clé (écart de
// plusieurs secondes) et la miniature intégrée décale le début de l'image. On
// réencode donc la vidéo, puis on remet la miniature dans un second passage.
use crate::{command, ffmpeg_path, find_tool, guard, lines};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Secondes depuis « 90 », « 1:30 », « 1:02:03 » ou « 1:02:03.5 ».
pub fn parse_time(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut total = 0.0;
    for p in &parts {
        if p.is_empty() || !p.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return None;
        }
        total = total * 60.0 + p.parse::<f64>().ok()?;
    }
    Some(total)
}

#[derive(Clone, Copy, Debug)]
pub struct Section {
    start: f64,
    end: Option<f64>,
}

impl Section {
    /// `None` si aucun extrait n'est demandé.
    pub fn parse(start: &str, end: &str) -> Result<Option<Section>, String> {
        let read = |s: &str| {
            if s.trim().is_empty() {
                return Ok(None);
            }
            parse_time(s).map(Some).ok_or(format!("Temps invalide : « {} ». Écrivez par exemple 1:30.", s.trim()))
        };
        let (start, end) = (read(start)?, read(end)?);
        if start.is_none() && end.is_none() {
            return Ok(None);
        }
        let start = start.unwrap_or(0.0);
        if end.is_some_and(|e| e <= start) {
            return Err("La fin de l'extrait doit être après le début.".into());
        }
        Ok(Some(Section { start, end }))
    }

    /// Suffixe du nom de fichier, ex. « [0m30-2m15] ».
    fn label(&self, end: f64) -> String {
        let f = |t: f64| {
            let t = t.round() as u64;
            match t / 3600 {
                0 => format!("{}m{:02}", t / 60, t % 60),
                h => format!("{h}h{:02}m{:02}", t % 3600 / 60, t % 60),
            }
        };
        format!("[{}-{}]", f(self.start), f(end))
    }
}

struct Media {
    duration: f64,
    video: Option<(u64, bool)>, // index du flux, 10 bits
    cover: Option<(u64, bool)>, // index du flux, PNG
    subtitles: Vec<String>, // langue de chaque piste
}

fn probe(src: &Path) -> Result<Media, String> {
    let out = command(find_tool("ffprobe").unwrap_or_else(|| "ffprobe".into()))
        .args(guard::limit(src.as_os_str(), false))
        .args(["-v", "error", "-show_streams", "-show_format", "-of", "json"])
        .arg(src)
        .output()
        .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| "Fichier téléchargé illisible.".to_string())?;
    let mut m = Media {
        duration: v["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.0),
        video: None,
        cover: None,
        subtitles: Vec::new(),
    };
    for s in v["streams"].as_array().into_iter().flatten() {
        if s["codec_type"] == "subtitle" {
            m.subtitles.push(s["tags"]["language"].as_str().unwrap_or("und").to_string());
        }
        if s["codec_type"] != "video" {
            continue;
        }
        let i = s["index"].as_u64();
        if s["disposition"]["attached_pic"] == 1 {
            m.cover = m.cover.or(i.map(|i| (i, s["codec_name"] == "png")));
        } else if m.video.is_none() {
            m.video = i.map(|i| (i, s["pix_fmt"].as_str().unwrap_or("").contains("10")));
        }
    }
    Ok(m)
}

/// Lance ffmpeg ; `on` reçoit le pid au départ puis les secondes déjà traitées.
fn ffmpeg(args: &[String], on: &mut dyn FnMut(Option<u32>, f64)) -> Result<(), String> {
    let mut child = command(ffmpeg_path())
        .args(["-y", "-hide_banner", "-loglevel", "error", "-nostats", "-progress", "pipe:1"])
        .args(guard::limited("ffmpeg", args))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    on(Some(child.id()), 0.0);
    let mut secs = 0.0;
    let mut stderr = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = stderr.read_to_end(&mut b);
        String::from_utf8_lossy(&b).trim().to_string()
    });
    for line in lines(child.stdout.take().unwrap()) {
        if let Some(us) = line.strip_prefix("out_time_us=").and_then(|x| x.trim().parse::<f64>().ok()) {
            secs = us / 1e6;
            on(None, secs);
        }
    }
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    // Windows peut redonner ce numéro à un autre programme : « Annuler » l'oublie.
    on(Some(0), secs);
    let errors = errors.join().unwrap_or_default();
    if ok { Ok(()) } else { Err(format!("Découpage impossible : {errors}")) }
}

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

/// Garde les sous-titres SRT entre `start` et `start + length`, recalés à zéro.
fn shift_srt(srt: &str, start: f64, length: f64) -> String {
    let time = |t: f64| {
        let ms = (t * 1000.0).round() as u64;
        format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
    };
    let mut out = String::new();
    let mut n = 0;
    for block in srt.replace('\r', "").split("\n\n") {
        let mut l = block.trim_start_matches('\n').lines().skip_while(|l| !l.contains(" --> "));
        let Some((a, b)) = l.next().and_then(|t| t.split_once(" --> ")) else { continue };
        let (Some(a), Some(b)) = (parse_time(a), parse_time(b)) else { continue };
        let (a, b) = ((a - start).max(0.0), (b - start).min(length));
        let text = l.collect::<Vec<_>>().join("\n");
        if b > a && !text.trim().is_empty() {
            n += 1;
            out.push_str(&format!("{n}\n{} --> {}\n{text}\n\n", time(a), time(b)));
        }
    }
    out
}

/// Coupe `src`. Renvoie le fichier créé, à côté de `src`, et l'étiquette à
/// ajouter à son nom.
pub fn cut(src: &Path, section: Section, on: &mut dyn FnMut(Option<u32>, f64)) -> Result<(PathBuf, String), String> {
    let media = probe(src)?;
    if media.duration > 0.0 && section.start >= media.duration {
        return Err(format!(
            "L'extrait commence après la fin de la vidéo, qui dure {}:{:02}.",
            media.duration as u64 / 60,
            media.duration as u64 % 60
        ));
    }
    // Certains fichiers ne disent pas leur durée : on coupe alors jusqu'au bout.
    let known = Some(media.duration).filter(|d| *d > 0.0);
    let end = section.end.map(|e| e.min(known.unwrap_or(e))).or(known);
    let length = end.map_or(f64::INFINITY, |e| e - section.start);
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_lowercase();
    // Vieux formats : ffmpeg y écrit mal nos codecs, et le TS perd le début de l'image.
    let known_format = ["mp4", "m4v", "mov", "mkv", "webm"].contains(&ext.as_str());
    let ext = if media.video.is_some() && !known_format { "mkv".to_string() } else { ext };
    let input = src.to_string_lossy().into_owned();
    let step1 = src.with_extension(format!("cut1.{ext}"));
    let step2 = src.with_extension(format!("cut2.{ext}"));
    let ss = format!("{:.3}", section.start);
    let limit = if end.is_some() { strings(&["-t", &format!("{length:.3}")]) } else { vec![] };

    // Un sous-titre commencé avant la coupe décalerait tout le fichier : on les
    // recale nous-mêmes.
    let mut subs: Vec<(String, &str)> = Vec::new();
    for (i, language) in media.subtitles.iter().enumerate() {
        let file = src.with_extension(format!("sub{i}.srt"));
        let path = file.to_string_lossy().into_owned();
        // Piste illisible : l'extrait vaut mieux sans elle que pas d'extrait.
        if ffmpeg(&strings(&["-i", &input, "-map", &format!("0:s:{i}"), "-c:s", "srt", &path]), &mut |pid, _| on(pid, 0.0)).is_err() {
            continue;
        }
        let text = shift_srt(&String::from_utf8_lossy(&std::fs::read(&file).unwrap_or_default()), section.start, length);
        if !text.is_empty() {
            std::fs::write(&file, text).map_err(|e| e.to_string())?;
            subs.push((path, language));
        }
    }

    // H.264 et H.265 refusent une largeur ou une hauteur impaire, que VP9 et AV1 acceptent.
    let even = "crop=trunc(iw/2)*2:trunc(ih/2)*2";
    let mut a;
    if let Some((index, ten_bits)) = media.video {
        a = if known_format {
            strings(&["-ss", &ss, "-i", &input])
        } else {
            // Sans index, ffmpeg tombe après l'image clé : partir 15 s plus tôt.
            let early = (section.start - 15.0).max(0.0);
            strings(&["-ss", &format!("{early:.3}"), "-i", &input, "-ss", &format!("{:.3}", section.start - early)])
        };
        a.extend(limit);
        a.extend(strings(&["-map", &format!("0:{index}"), "-map", "0:a?"]));
        a.extend(if ext == "webm" {
            strings(&["-c:v", "libvpx-vp9", "-crf", "24", "-b:v", "0", "-deadline", "realtime", "-cpu-used", "4", "-row-mt", "1", "-c:a", "libopus", "-b:a", "160k"])
        } else if ten_bits {
            strings(&["-vf", even, "-c:v", "libx265", "-crf", "18", "-preset", "fast", "-tag:v", "hvc1", "-x265-params", "log-level=error", "-c:a", "aac", "-b:a", "256k"])
        } else {
            strings(&["-vf", even, "-c:v", "libx264", "-crf", "18", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "256k"])
        });
        if ext == "mp4" {
            a.extend(strings(&["-movflags", "+faststart"]));
        }
    } else {
        // Audio seul : la copie est déjà précise à quelques centièmes de seconde.
        a = strings(&["-i", &input, "-ss", &ss]);
        a.extend(limit);
        a.extend(strings(&["-map", "0:a", "-c:a", if ext == "flac" { "flac" } else { "copy" }]));
    }
    a.push(step1.to_string_lossy().into_owned());
    ffmpeg(&a, &mut |pid, secs| on(pid, if length.is_finite() { (secs / length).clamp(0.0, 1.0) } else { 0.0 }))?;

    let end = match end {
        Some(e) => e,
        None => section.start + probe(&step1)?.duration,
    };

    let mut result = step1.clone();
    if media.cover.is_some() || !subs.is_empty() {
        let mut a = strings(&["-i", &step1.to_string_lossy(), "-i", &input]);
        for (file, _) in &subs {
            a.extend(strings(&["-i", file]));
        }
        a.extend(strings(&["-map", "0:V?", "-map", "0:a?"]));
        for (i, (_, language)) in subs.iter().enumerate() {
            a.extend(strings(&["-map", &(i + 2).to_string(), &format!("-metadata:s:s:{i}"), &format!("language={language}")]));
        }
        match media.cover {
            // En MKV la miniature est une pièce jointe, pas un flux.
            Some((cover, png)) if ext == "mkv" => {
                let (kind, mime) = if png { ("png", "image/png") } else { ("jpg", "image/jpeg") };
                let image = src.with_extension(format!("cover.{kind}")).to_string_lossy().into_owned();
                let _ = ffmpeg(&strings(&["-i", &input, "-map", &format!("0:{cover}"), "-c", "copy", "-frames:v", "1", "-update", "1", &image]), &mut |_, _| {});
                a.extend(strings(&["-attach", &image, "-metadata:s:t", &format!("mimetype={mime}"), "-metadata:s:t", &format!("filename=cover.{kind}")]));
            }
            Some((cover, _)) => {
                let n = if media.video.is_some() { 1 } else { 0 };
                a.extend(strings(&["-map", &format!("1:{cover}"), &format!("-disposition:v:{n}"), "attached_pic"]));
            }
            None => {}
        }
        a.extend(strings(&["-c", "copy", "-map_metadata", "0", "-map_chapters", "0"]));
        if !subs.is_empty() {
            a.extend(strings(&["-c:s", match ext.as_str() { "mp4" => "mov_text", "webm" => "webvtt", _ => "srt" }]));
        }
        if ext == "mp4" {
            a.extend(strings(&["-movflags", "+faststart"]));
        }
        a.push(step2.to_string_lossy().into_owned());
        // Certains formats (Opus) refusent l'image : l'extrait reste bon sans elle.
        if ffmpeg(&a, &mut |pid, _| on(pid, 1.0)).is_ok() {
            result = step2;
        }
    }
    // Garde la date du fichier (option « Date d'origine »).
    if let Ok(t) = std::fs::metadata(src).and_then(|m| m.modified()) {
        let _ = std::fs::File::options().write(true).open(&result).and_then(|f| f.set_modified(t));
    }
    Ok((result, section.label(end)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(parse_time("90"), Some(90.0));
        assert_eq!(parse_time(" 1:30 "), Some(90.0));
        assert_eq!(parse_time("1:02:03,5"), Some(3723.5));
        for bad in ["", "abc", "1:", "-5", "1:2:3:4"] {
            assert_eq!(parse_time(bad), None, "{bad}");
        }
    }

    #[test]
    fn sections() {
        assert!(Section::parse("", " ").unwrap().is_none());
        assert!(Section::parse("2:00", "1:00").is_err());
        assert!(Section::parse("x", "").is_err());
        assert_eq!(Section::parse("0:30", "2:15").unwrap().unwrap().label(135.0), "[0m30-2m15]");
        assert_eq!(Section::parse("", "1:00:05").unwrap().unwrap().label(3605.0), "[0m00-1h00m05]");
    }

    /// Un site peut servir sous le nom d'une vidéo une liste qui en désigne d'autres.
    #[test]
    fn a_disguised_playlist_opens_nothing() {
        let dir = std::env::temp_dir().join(format!("ydl-trim-list-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let other = dir.join("autre.mp4").to_string_lossy().replace('\\', "/");
        let o = command("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "sine=d=9", &other]).output().unwrap();
        assert!(o.status.success() && probe(Path::new(&other)).unwrap().duration > 8.0);
        let dash = format!(
            "<?xml version=\"1.0\"?><MPD xmlns=\"urn:mpeg:dash:schema:mpd:2011\" profiles=\"urn:mpeg:dash:profile:isoff-on-demand:2011\" type=\"static\" \
             mediaPresentationDuration=\"PT9S\"><Period><AdaptationSet mimeType=\"audio/mp4\"><Representation id=\"1\" bandwidth=\"9\"><BaseURL>{other}</BaseURL>\
             </Representation></AdaptationSet></Period></MPD>"
        );
        let hls = format!("#EXTM3U\n#EXT-X-TARGETDURATION:9\n#EXTINF:9,\n{other}\n#EXT-X-ENDLIST\n");
        for (name, text) in [("a.mp4", dash), ("a.m3u8", hls), ("b.mp4", "ffconcat version 1.0\nfile autre.mp4\n".into())] {
            let src = dir.join(name);
            std::fs::write(&src, text).unwrap();
            assert_eq!(probe(&src).map_or(0.0, |m| m.duration), 0.0, "{name}");
            let args = ["-i", &src.to_string_lossy(), "-c", "copy", &dir.join("sortie.mkv").to_string_lossy()].map(String::from);
            assert!(ffmpeg(&args, &mut |_, _| {}).unwrap_err().contains("not on whitelist"), "{name}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn open_ended_clip_of_a_file_without_duration() {
        let dir = std::env::temp_dir().join(format!("ydl-trim-nodur-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Écrit dans un tube, un WEBM ne connaît pas sa durée.
        let o = command("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc2=s=160x90:r=10:d=4", "-c:v", "libvpx-vp9", "-deadline", "realtime", "-f", "webm", "pipe:1"])
            .output()
            .unwrap();
        let src = dir.join("src.webm");
        std::fs::write(&src, o.stdout).unwrap();
        assert_eq!(probe(&src).unwrap().duration, 0.0);
        let (file, label) = cut(&src, Section::parse("0:01", "").unwrap().unwrap(), &mut |_, _| {}).unwrap();
        assert!((probe(&file).unwrap().duration - 3.0).abs() < 0.2);
        assert_eq!(label, "[0m01-0m04]");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cut_ts_keeps_the_whole_picture() {
        let dir = std::env::temp_dir().join(format!("ydl-trim-ts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.ts");
        let o = command("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc2=s=160x90:r=30:d=12", "-f", "lavfi", "-i", "sine=d=12", "-c:v", "libx264", "-g", "150", "-c:a", "aac"])
            .arg(&src)
            .output()
            .unwrap();
        assert!(o.status.success());
        let (file, _) = cut(&src, Section::parse("0:03", "0:07").unwrap().unwrap(), &mut |_, _| {}).unwrap();
        assert_eq!(file.extension().unwrap(), "mkv");
        let o = command("ffprobe").args(["-v", "error", "-count_frames", "-select_streams", "v", "-show_entries", "stream=nb_read_frames,start_time", "-of", "csv=p=0"]).arg(&file).output().unwrap();
        let line = crate::first_line(&o.stdout);
        let v: Vec<f64> = line.split(',').filter_map(|x| x.parse().ok()).collect();
        assert!(v[0] < 0.1 && (v[1] - 120.0).abs() <= 2.0, "{line}");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn json(p: &Path) -> Value {
        let o = command("ffprobe")
            .args(["-v", "error", "-show_streams", "-show_format", "-show_chapters", "-of", "json"])
            .arg(p)
            .output()
            .unwrap();
        serde_json::from_slice(&o.stdout).unwrap()
    }

    /// Fichier de 40 s, une image clé toutes les 5 s, miniature et chapitres.
    fn check(name: &str, codec: &[&str], ext: &str, cover_expected: bool) {
        let dir = std::env::temp_dir().join(format!("ydl-trim-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let run = |a: &[&str]| {
            let o = command("ffmpeg").current_dir(&dir).args(["-y", "-loglevel", "error"]).args(a).output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        };
        std::fs::write(dir.join("meta.txt"), ";FFMETADATA1\ntitle=Essai\n[CHAPTER]\nTIMEBASE=1/1\nSTART=0\nEND=15\ntitle=A\n[CHAPTER]\nTIMEBASE=1/1\nSTART=15\nEND=40\ntitle=B\n").unwrap();
        let src = format!("src.{ext}");
        let video = codec.contains(&"-c:v");
        let mut a = vec!["-f", "lavfi", "-i", "sine=440:d=40", "-i", "meta.txt"];
        if video {
            a.extend(["-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=40", "-map", "2:v", "-g", "150", "-keyint_min", "150"]);
        }
        a.extend(["-map", "0:a", "-map_metadata", "1", "-map_chapters", "1"]);
        a.extend(codec);
        a.push(&src);
        run(&a);
        if cover_expected {
            run(&["-f", "lavfi", "-i", "color=red:s=320x180", "-frames:v", "1", "c.jpg"]);
            let full = format!("full.{ext}");
            if ext == "mkv" {
                run(&["-i", &src, "-map", "0", "-c", "copy", "-attach", "c.jpg", "-metadata:s:t", "mimetype=image/jpeg", &full]);
            } else {
                run(&["-i", &src, "-i", "c.jpg", "-map", "0:V?", "-map", "0:a", "-map", "1", "-c", "copy", if video { "-disposition:v:1" } else { "-disposition:v:0" }, "attached_pic", &full]);
            }
            std::fs::rename(dir.join(&full), dir.join(&src)).unwrap();
        }
        let section = Section::parse("0:13", "0:23").unwrap().unwrap();
        let (first, label) = cut(&dir.join(&src), section, &mut |_, _| {}).unwrap();
        assert_eq!(label, "[0m13-0m23]");
        assert_eq!(first.extension().unwrap().to_str().unwrap(), ext);
        let v = json(&first);
        let near = |x: &Value, want: f64, what: &str| {
            if let Some(x) = x.as_str().and_then(|x| x.parse::<f64>().ok()) {
                assert!((x - want).abs() < 0.15, "{name} {what} = {x}, attendu {want}");
            }
        };
        near(&v["format"]["duration"], 10.0, "durée");
        let mut covers = 0;
        for s in v["streams"].as_array().unwrap() {
            if s["disposition"]["attached_pic"] == 1 {
                covers += 1;
            } else if s["codec_type"] != "data" {
                near(&s["start_time"], 0.0, "début");
                near(&s["duration"], 10.0, "durée du flux");
            }
        }
        assert_eq!(covers, cover_expected as i32, "{name} miniature");
        assert!(v.to_string().contains("Essai"), "{name} titre");
        for c in v["chapters"].as_array().into_iter().flatten() {
            let end: f64 = c["end_time"].as_str().unwrap().parse().unwrap();
            assert!(end < 10.2, "{name} chapitre jusqu'à {end}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Sous-titres à 11-14 s (à cheval sur le début), 16-18 s et 30-32 s ; coupe 13-23 s.
    fn check_subtitles(ext: &str, codecs: &[&str]) {
        let dir = std::env::temp_dir().join(format!("ydl-trim-subs-{ext}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("s.srt"), "1\n00:00:11,000 --> 00:00:14,000\nun\n\n2\n00:00:16,000 --> 00:00:18,000\ndeux\n\n3\n00:00:30,000 --> 00:00:32,000\ntrois\n").unwrap();
        let o = command("ffmpeg").current_dir(&dir)
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=40", "-f", "lavfi", "-i", "sine=440:d=40", "-i", "s.srt"])
            .args(["-map", "0", "-map", "1", "-map", "2", "-g", "150"])
            .args(codecs).arg(format!("src.{ext}"))
            .output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let section = Section::parse("0:13", "0:23").unwrap().unwrap();
        let (out, _) = cut(&dir.join(format!("src.{ext}")), section, &mut |_, _| {}).unwrap();
        assert_eq!(out.extension().unwrap(), ext);
        let v = json(&out);
        for s in v["streams"].as_array().unwrap().iter().filter(|s| s["codec_type"] != "subtitle") {
            let start: f64 = s["start_time"].as_str().unwrap().parse().unwrap();
            assert!(start.abs() < 0.1, "{ext} commence à {start}");
        }
        let d: f64 = v["format"]["duration"].as_str().unwrap().parse().unwrap();
        assert!((d - 10.0).abs() < 0.15, "durée {d}");
        let o = command("ffmpeg").args(["-loglevel", "error", "-i"]).arg(&out).args(["-map", "0:s", "-f", "srt", "-"]).output().unwrap();
        let srt = String::from_utf8_lossy(&o.stdout).replace('\r', "");
        let cue = srt.lines().zip(srt.lines().skip(1)).find(|(_, t)| *t == "deux").map(|(t, _)| t.to_string());
        let cue = cue.unwrap_or_else(|| panic!("sous-titre perdu : {srt}"));
        assert!(cue.starts_with("00:00:03,0") || cue.starts_with("00:00:02,9"), "{srt}");
        assert!(cue.contains("--> 00:00:05,0") || cue.contains("--> 00:00:04,9"), "{srt}");
        assert!(srt.contains("00:00:00,000 --> 00:00:01,0"), "{srt}");
        assert!(!srt.contains("trois"), "{srt}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cut_mp4_subtitles_stay_in_sync() { check_subtitles("mp4", &["-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", "-c:s", "mov_text"]); }
    #[test]
    fn cut_mkv_subtitles_stay_in_sync() { check_subtitles("mkv", &["-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", "-c:s", "srt"]); }
    #[test]
    fn cut_webm_subtitles_stay_in_sync() { check_subtitles("webm", &["-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8", "-c:a", "libopus", "-c:s", "webvtt"]); }

    #[test]
    fn cut_odd_dimensions() {
        let dir = std::env::temp_dir().join(format!("ydl-trim-odd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for pix in ["yuv420p", "yuv420p10le"] {
            let o = command("ffmpeg").current_dir(&dir)
                .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=4", "-vf"])
                .arg(format!("scale=321:181,format={pix}"))
                .args(["-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8", "odd.mp4"])
                .output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            let src = dir.join("odd.mp4");
            assert_eq!(json(&src)["streams"][0]["width"], 321);
            let section = Section::parse("0:01", "0:03").unwrap().unwrap();
            let mut last_pid = None;
            let (out, _) = cut(&src, section, &mut |pid, _| last_pid = pid.or(last_pid)).unwrap();
            let v = json(&out);
            assert_eq!((v["streams"][0]["width"].as_u64(), v["streams"][0]["height"].as_u64()), (Some(320), Some(180)));
            assert_eq!(last_pid, Some(0), "le numéro de ffmpeg doit être oublié");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cut_mp4() { check("mp4", &["-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac"], "mp4", true); }
    #[test]
    fn cut_mkv() { check("mkv", &["-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac"], "mkv", true); }
    #[test]
    fn cut_webm() { check("webm", &["-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8", "-c:a", "libopus"], "webm", false); }
    #[test]
    fn cut_10bit() { check("hevc", &["-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le", "-c:a", "aac"], "mp4", true); }
    #[test]
    fn cut_10bit_mkv() { check("hevcmkv", &["-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le", "-c:a", "aac"], "mkv", true); }
    #[test]
    fn cut_mp3() { check("mp3", &["-c:a", "libmp3lame", "-q:a", "0"], "mp3", true); }
    #[test]
    fn cut_m4a() { check("m4a", &["-c:a", "aac"], "m4a", true); }
    #[test]
    fn cut_flac() { check("flac", &["-c:a", "flac"], "flac", true); }
    #[test]
    fn cut_opus() { check("opus", &["-c:a", "libopus"], "opus", false); }
    #[test]
    fn cut_wav() { check("wav", &["-c:a", "pcm_s16le"], "wav", false); }
}
