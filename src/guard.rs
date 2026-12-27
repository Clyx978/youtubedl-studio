// Garde : un fichier venu d'un site peut en désigner d'autres (DASH, HLS…), que ffmpeg et ffprobe
// ouvriraient aussi, où qu'ils soient. yt-dlp lance ces outils lui-même, sans option pour l'éviter :
// l'app se met donc à leur place, puis lance le vrai en limitant ce que chaque entrée peut ouvrir.
use crate::{command, group_with, temp_root};
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Le dossier des vrais outils, donné à yt-dlp qui le transmet.
pub const REAL: &str = "YDL_FFMPEG";

const TOOLS: [&str; 2] = ["ffmpeg.exe", "ffprobe.exe"];

/// Formats qui se suffisent à eux-mêmes, parmi ceux que yt-dlp accepte. ffmpeg ignore les noms qu'il
/// ne connaît pas. Ne jamais y mettre hls, dash, imf, concat, sdp, rtsp, avisynth…
const MEDIA: &str = "mov,matroska,avi,flv,live_flv,mpeg,mpegts,mpegvideo,m4v,mjpeg,h264,hevc,vvc,av1,obu,ivf,asf,asf_o,ogg,nut,mxf,rm,swf,dv,\
    aac,ac3,eac3,ac4,aiff,amr,amrnb,amrwb,ape,au,caf,dsf,iff,dts,dtshd,flac,loas,mp3,mlp,truehd,mpc,mpc8,shn,tak,tta,voc,w64,wav,wv,\
    libgme,libmodplug,libopenmpt,image2,jpeg_pipe,jpeg_mpf,png_pipe,apng,webp_pipe,webp_anim,gif,gif_pipe,bmp_pipe,tiff_pipe,ico,\
    jpegxl_pipe,jpegxl_anim,ffmetadata,sami,scc,subviewer,subviewer1,microdvd,mpl2,stl";

/// À part : une vidéo peut en avoir plus de cent, et Windows limite la longueur d'une commande.
const SUBTITLES: &str = "srt,webvtt,ass,lrc";

/// Une liste lue sur internet ne mène qu'à internet (réglage habituel de ffmpeg pour http).
const NETWORK: &str = "http,https,tls,rtp,tcp,udp,crypto,httpproxy,data";

/// L'option à mettre devant une entrée. `list` : une liste écrite par yt-dlp, pour couper les sponsors.
pub fn limit(input: &OsStr, list: bool) -> [OsString; 2] {
    let path = input.to_string_lossy();
    let input = path.to_lowercase();
    if ["http://", "https://", "data:"].iter().any(|x| input.starts_with(x)) {
        return ["-protocol_whitelist".into(), NETWORK.into()];
    }
    // Presque tous les sous-titres : nommer leur format est aussi sûr, et plus court.
    let mut start = [0; 6];
    let mut read = || std::fs::File::open(path.trim_start_matches("file:"))?.read_exact(&mut start);
    if input.ends_with(".vtt") && read().is_ok() && start == *b"WEBVTT" {
        return ["-f".into(), "webvtt".into()];
    }
    let subtitles = [".srt", ".vtt", ".ass", ".ssa", ".lrc"].iter().any(|x| input.ends_with(x));
    let formats = [SUBTITLES, MEDIA, "concat"][..if subtitles { 1 } else { 2 + list as usize }].join(",");
    ["-format_whitelist".into(), formats.into()]
}

/// Les arguments d'un outil, avec cette option devant chaque entrée.
pub fn limited<T: Into<OsString>>(tool: &str, args: impl IntoIterator<Item = T>) -> Vec<OsString> {
    let mut args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    if tool.starts_with("ffprobe") {
        // Une seule entrée, toujours à la fin.
        let limit = limit(args.last().map(OsString::as_os_str).unwrap_or_default(), false);
        args.splice(0..0, limit);
        return args;
    }
    let next = |i: usize| args.get(i + 1).map(OsString::as_os_str).unwrap_or_default();
    let (mut out, mut list) = (Vec::new(), false);
    for (i, a) in args.iter().enumerate() {
        if a == "-i" {
            out.extend(limit(next(i), list));
            list = false;
        }
        list |= a == "-f" && next(i) == "concat";
        out.push(a.clone());
    }
    out
}

/// Vidé à chaque lancement de l'app : la garde suit ses mises à jour.
pub fn dir() -> PathBuf {
    temp_root().join("guard")
}

/// Met l'app à la place des outils dans `dir`.
pub fn prepare(dir: &Path) -> Result<(), String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    for file in TOOLS.map(|t| dir.join(t)).iter().filter(|f| !f.is_file()) {
        // Un lien ne prend ni temps ni place. Impossible d'un disque à l'autre : une copie.
        let link = |app: PathBuf| std::fs::hard_link(&app, file).or_else(|_| std::fs::copy(&app, file).map(drop));
        std::fs::create_dir_all(dir)
            .and_then(|_| std::env::current_exe())
            .and_then(link)
            .map_err(|e| format!("Impossible de créer {} : {e}", file.display()))?;
        // Bloquée, elle ferait dire à yt-dlp que ffmpeg n'est pas installé.
        if command(file).arg("-version").env_remove(REAL).output().is_err() {
            let _ = std::fs::remove_file(file);
            return Err("ffmpeg : installé, mais ne se lance pas. Un antivirus l'a peut-être bloqué : autorisez YoutubeDL Studio, puis réessayez.".into());
        }
    }
    Ok(())
}

/// Lancée à la place d'un outil : lance le vrai et rend son code de sortie. `None` : c'est l'app.
pub fn run() -> Option<i32> {
    let exe = std::env::current_exe().ok()?;
    let tool = TOOLS.into_iter().find(|t| exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(t)))?;
    let real = std::env::var_os(REAL).map(PathBuf::from).filter(|d| d.is_absolute());
    let Some(real) = real.map(|d| d.join(tool)) else {
        eprintln!("YoutubeDL Studio : {tool} introuvable");
        return Some(1);
    };
    // Sans ce dossier, une garde lancée par erreur à la place du vrai s'arrête là.
    let started = command(&real).env_remove(REAL).args(limited(tool, std::env::args_os().skip(1))).spawn();
    let code = started.and_then(|mut child| {
        let _group = group_with(&child); // yt-dlp n'arrêterait que la garde
        child.wait()
    });
    match code {
        Ok(code) => Some(code.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("YoutubeDL Studio : {} : {e}", real.display());
            Some(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les arguments, chaque liste remplacée par son nom.
    fn short(tool: &str, args: &[&str]) -> Vec<String> {
        let all = format!("{SUBTITLES},{MEDIA}");
        let names = [(format!("{all},concat"), "LISTE"), (all, "MEDIA"), (SUBTITLES.into(), "SOUS-TITRES"), (NETWORK.into(), "RESEAU")];
        limited(tool, args).iter().map(|a| a.to_string_lossy().into_owned()).map(|a| names.iter().find(|(l, _)| *l == a).map_or(a, |(_, n)| n.to_string())).collect()
    }

    #[test]
    fn every_input_is_limited() {
        let (f, p) = ("-format_whitelist", "-protocol_whitelist");
        assert_eq!(
            short("ffmpeg.exe", &["-y", "-i", "file:a.mp4", "-i", "file:a.fr.VTT", "-i", "file:a.meta", "-c", "copy", "file:s.mp4"]),
            ["-y", f, "MEDIA", "-i", "file:a.mp4", f, "SOUS-TITRES", "-i", "file:a.fr.VTT", f, "MEDIA", "-i", "file:a.meta", "-c", "copy", "file:s.mp4"]
        );
        // La liste des morceaux, et elle seule.
        assert_eq!(
            short("ffmpeg.exe", &["-f", "concat", "-safe", "0", "-i", "file:l.concat", "-i", "file:a.mp4", "-f", "mp4", "s"]),
            ["-f", "concat", "-safe", "0", f, "LISTE", "-i", "file:l.concat", f, "MEDIA", "-i", "file:a.mp4", "-f", "mp4", "s"]
        );
        // ffmpeg qui télécharge.
        assert_eq!(short("ffmpeg.exe", &["-i", "HTTPS://h/a.srt"]), [p, "RESEAU", "-i", "HTTPS://h/a.srt"]);
        assert_eq!(short("ffmpeg.exe", &["-i", "data:x,y"]), [p, "RESEAU", "-i", "data:x,y"]);
        // Tout le reste est un fichier, quoi qu'il prétende.
        for x in ["-", "C:\\a.mp4", "\\\\h\\p\\a", "file:https://h/a", "rtsp://h/a", "concat:a|b", " http://h"] {
            assert_eq!(short("ffmpeg.exe", &["-i", x]), [f, "MEDIA", "-i", x], "{x}");
        }
        assert_eq!(short("ffprobe.exe", &["-show_streams", "file:a.mp4"]), [f, "MEDIA", "-show_streams", "file:a.mp4"]);
        // Sans entrée, et sans rien changer au reste.
        for a in [&["-bsfs"][..], &[], &["-i"], &["-metadata", "title=é \"🎉\" \\", "", "-f", "concat"]] {
            assert_eq!(short("ffmpeg.exe", a).iter().filter(|x| *x != f && *x != "MEDIA").collect::<Vec<_>>(), a);
        }
    }

    /// Reconnu à son contenu : mal nommé, un fichier SRT doit rester lisible.
    #[test]
    fn a_webvtt_file_is_named() {
        let file = std::env::temp_dir().join(format!("ydl-guard-é-{}.VTT", std::process::id()));
        for (text, option) in [("WEBVTT\n\n", "-f"), ("1\n00:00:01,000", "-format_whitelist"), ("", "-format_whitelist")] {
            std::fs::write(&file, text).unwrap();
            for input in [file.clone().into(), format!("file:{}", file.display()).into()] as [OsString; 2] {
                assert_eq!(limit(&input, false)[0], option, "{text}");
            }
        }
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn no_format_that_opens_other_files() {
        for bad in ["hls", "dash", "imf", "concat", "concatf", "sdp", "rtsp", "rtp", "sap", "avisynth", "vapoursynth", "mlv", "vobsub", "dvdvideo", "webm_dash_manifest", "lavfi", "dshow", "gdigrab"] {
            assert!(!MEDIA.split(',').chain(SUBTITLES.split(',')).any(|x| x == bad), "{bad}");
        }
        assert!(!format!("{MEDIA}{SUBTITLES}{NETWORK}").contains(char::is_whitespace));
        assert!(!NETWORK.contains("file"));
    }

    #[test]
    fn the_app_takes_the_place_of_the_tools() {
        let dir = std::env::temp_dir().join(format!("ydl-guard-{}", std::process::id()));
        let size = |t: &str| std::fs::metadata(dir.join(t)).map(|m| m.len()).ok();
        let app = std::fs::metadata(std::env::current_exe().unwrap()).unwrap().len();
        prepare(&dir).unwrap();
        prepare(&dir).unwrap();
        std::fs::remove_file(dir.join(TOOLS[1])).unwrap();
        prepare(&dir).unwrap();
        assert_eq!(TOOLS.map(size), [Some(app); 2]);
        // Pas de place pour la garde : une erreur, jamais le vrai outil.
        let e = prepare(&dir.join(TOOLS[0])).unwrap_err();
        assert!(e.starts_with("Impossible de créer ") && e.contains("ffmpeg.exe : "), "{e}");
        assert_eq!(run(), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
