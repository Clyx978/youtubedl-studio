// Extrait « de x à x » : coupe précise du fichier téléchargé.
//
// Une simple copie des flux ne peut couper que sur une image clé (écart de
// plusieurs secondes) et la miniature intégrée décale le début de l'image. On
// réencode donc la vidéo, puis on remet la miniature dans un second passage.
use crate::{command, ffmpeg_path, find_tool};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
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
    fn label(&self, duration: f64) -> String {
        let f = |t: f64| {
            let t = t.round() as u64;
            match t / 3600 {
                0 => format!("{}m{:02}", t / 60, t % 60),
                h => format!("{h}h{:02}m{:02}", t % 3600 / 60, t % 60),
            }
        };
        format!("[{}-{}]", f(self.start), f(self.end.unwrap_or(duration)))
    }
}

struct Media {
    duration: f64,
    video: Option<(u64, bool)>, // index du flux, 10 bits
    cover: Option<(u64, bool)>, // index du flux, PNG
}

fn probe(src: &Path) -> Result<Media, String> {
    let out = command(find_tool("ffprobe").unwrap_or_else(|| "ffprobe".into()))
        .args(["-v", "error", "-show_streams", "-show_format", "-of", "json"])
        .arg(src)
        .output()
        .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| "Fichier téléchargé illisible.".to_string())?;
    let mut m = Media {
        duration: v["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.0),
        video: None,
        cover: None,
    };
    for s in v["streams"].as_array().into_iter().flatten().filter(|s| s["codec_type"] == "video") {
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
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    on(Some(child.id()), 0.0);
    let mut stderr = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = stderr.read_to_end(&mut b);
        String::from_utf8_lossy(&b).trim().to_string()
    });
    for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
        if let Some(us) = line.strip_prefix("out_time_us=").and_then(|x| x.trim().parse::<f64>().ok()) {
            on(None, us / 1e6);
        }
    }
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    let errors = errors.join().unwrap_or_default();
    if ok { Ok(()) } else { Err(format!("Découpage impossible : {errors}")) }
}

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

/// Coupe `src` et range le résultat dans `out_dir`, sans jamais écraser un
/// fichier existant. Renvoie le fichier créé.
pub fn cut(src: &Path, section: Section, out_dir: &Path, on: &mut dyn FnMut(Option<u32>, f64)) -> Result<PathBuf, String> {
    let media = probe(src)?;
    if media.duration > 0.0 && section.start >= media.duration {
        return Err(format!(
            "L'extrait commence après la fin de la vidéo, qui dure {}:{:02}.",
            media.duration as u64 / 60,
            media.duration as u64 % 60
        ));
    }
    let end = match section.end {
        Some(e) if media.duration > 0.0 => e.min(media.duration),
        Some(e) => e,
        None => media.duration,
    };
    let length = end - section.start;
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_lowercase();
    let input = src.to_string_lossy().into_owned();
    let step1 = src.with_extension(format!("cut1.{ext}"));
    let step2 = src.with_extension(format!("cut2.{ext}"));
    let (ss, t) = (format!("{:.3}", section.start), format!("{length:.3}"));

    let mut a;
    if let Some((index, ten_bits)) = media.video {
        a = strings(&["-ss", &ss, "-i", &input, "-t", &t, "-map", &format!("0:{index}"), "-map", "0:a?", "-map", "0:s?", "-c:s", "copy"]);
        a.extend(if ext == "webm" {
            strings(&["-c:v", "libvpx-vp9", "-crf", "24", "-b:v", "0", "-deadline", "realtime", "-cpu-used", "4", "-row-mt", "1", "-c:a", "libopus", "-b:a", "160k"])
        } else if ten_bits {
            strings(&["-c:v", "libx265", "-crf", "18", "-preset", "fast", "-tag:v", "hvc1", "-x265-params", "log-level=error", "-c:a", "aac", "-b:a", "256k"])
        } else {
            strings(&["-c:v", "libx264", "-crf", "18", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "256k"])
        });
        if ext == "mp4" {
            a.extend(strings(&["-movflags", "+faststart"]));
        }
    } else {
        // Audio seul : la copie est déjà précise à quelques centièmes de seconde.
        a = strings(&["-i", &input, "-ss", &ss, "-t", &t, "-map", "0:a", "-c:a", if ext == "flac" { "flac" } else { "copy" }]);
    }
    a.push(step1.to_string_lossy().into_owned());
    ffmpeg(&a, &mut |pid, secs| on(pid, if length > 0.0 { (secs / length).clamp(0.0, 1.0) } else { 0.0 }))?;

    let mut result = step1.clone();
    if let Some((cover, png)) = media.cover {
        let mut a = strings(&["-i", &step1.to_string_lossy()]);
        if ext == "mkv" {
            // En MKV la miniature est une pièce jointe, pas un flux.
            let (kind, mime) = if png { ("png", "image/png") } else { ("jpg", "image/jpeg") };
            let image = src.with_extension(format!("cover.{kind}")).to_string_lossy().into_owned();
            let _ = ffmpeg(&strings(&["-i", &input, "-map", &format!("0:{cover}"), "-c", "copy", "-frames:v", "1", "-update", "1", &image]), &mut |_, _| {});
            a.extend(strings(&["-map", "0", "-c", "copy", "-attach", &image]));
            a.extend(strings(&["-metadata:s:t", &format!("mimetype={mime}"), "-metadata:s:t", &format!("filename=cover.{kind}")]));
        } else {
            let n = if media.video.is_some() { 1 } else { 0 };
            a.extend(strings(&["-i", &input, "-map", "0:V?", "-map", "0:a?", "-map", "0:s?", "-map", &format!("1:{cover}")]));
            a.extend(strings(&["-c", "copy", "-map_metadata", "0", "-map_chapters", "0", &format!("-disposition:v:{n}"), "attached_pic"]));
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

    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let stem = src.file_stem().unwrap_or_default().to_string_lossy();
    let label = section.label(media.duration);
    let target = (1..)
        .map(|n| match n {
            1 => out_dir.join(format!("{stem} {label}.{ext}")),
            n => out_dir.join(format!("{stem} {label} ({n}).{ext}")),
        })
        .find(|p| !p.exists())
        .unwrap();
    std::fs::rename(&result, &target).map_err(|e| e.to_string())?;
    Ok(target)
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
        assert_eq!(Section::parse("0:30", "2:15").unwrap().unwrap().label(999.0), "[0m30-2m15]");
        assert_eq!(Section::parse("", "1:00:05").unwrap().unwrap().label(9999.0), "[0m00-1h00m05]");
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
        let out = dir.join("out");
        let first = cut(&dir.join(&src), section, &out, &mut |_, _| {}).unwrap();
        let second = cut(&dir.join(&src), section, &out, &mut |_, _| {}).unwrap();
        assert_ne!(first, second);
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

    #[test]
    fn cut_mp4() { check("mp4", &["-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac"], "mp4", true); }
    #[test]
    fn cut_mkv() { check("mkv", &["-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac"], "mkv", true); }
    #[test]
    fn cut_webm() { check("webm", &["-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8", "-c:a", "libopus"], "webm", false); }
    #[test]
    fn cut_10bit() { check("hevc", &["-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le", "-c:a", "aac"], "mp4", true); }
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
