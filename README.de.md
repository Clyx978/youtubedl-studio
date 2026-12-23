# YoutubeDL Studio

[Français](README.md) · [English](README.en.md) · [Español](README.es.md) · **Deutsch** · [Português](README.pt.md)

Windows-Desktop-App (Rust + Tauri), die YouTube-Videos und -Audio mit **yt-dlp** auf Ihren PC herunterlädt.

> Der Code dieses Projekts ist von [Claude](https://claude.com), der KI von Anthropic, geschrieben.

**[⬇ Neueste Version herunterladen](https://github.com/Clyx978/youtubedl-studio/releases/latest)** · Windows 10 und 11, 64 Bit

![Die App mit einem analysierten Video und einer Download-Warteschlange](captures/accueil-de.png)

| Eine Playlist | Erweiterte Optionen |
|---|---|
| ![Videos einer Playlist mit Kontrollkästchen](captures/playlist-de.png) | ![Erweiterte Optionen: Vorschaubild, Untertitel, Ausschnitt…](captures/options-de.png) |

*Videos in den Screenshots: [NASA](https://www.nasa.gov). Die NASA unterstützt weder dieses Projekt noch seinen Autor.*

## Installieren

Laden Sie das Setup der neuesten Version von der Seite **[Releases](https://github.com/Clyx978/youtubedl-studio/releases/latest)** herunter und starten Sie es (Windows 10/11, 64 Bit). Es ist nicht signiert: Wenn Windows „Der Computer wurde durch Windows geschützt“ anzeigt, klicken Sie auf „Weitere Informationen“ und dann auf „Trotzdem ausführen“. Sonst muss nichts von Hand installiert werden, und Administratorrechte sind nicht nötig: Die App wird für den aktuellen Benutzer installiert.

- Das Installationsprogramm fügt die App zum Startmenü und zu „Installierte Apps“ hinzu (saubere Deinstallation).
- WebView2 wird automatisch installiert, falls es fehlt (in Windows 11 bereits enthalten).
- **Beim ersten Start** lädt die App ihre Komponenten herunter (~190 MB, nur einmal), nach `%LOCALAPPDATA%\local.youtubedl.studio\bin`:
  - **yt-dlp**: die Download-Engine
  - **FFmpeg**: Audio/Video zusammenführen, umwandeln, schneiden
  - **Deno**: JavaScript-Laufzeit, die YouTube verlangt

Internet ist nötig, für diesen ersten Start wie auch zum Herunterladen. Wird eine Komponente gelöscht, lädt die App sie beim nächsten Start erneut herunter. Um alles zu entfernen, deinstallieren Sie die App und löschen Sie dann den Ordner `%LOCALAPPDATA%\local.youtubedl.studio`.

## Sprachen

Französisch, Englisch, Spanisch, Deutsch und Portugiesisch. Die App verwendet die Sprache von Windows; über das Menü oben können Sie sie ändern.

## Aktualisieren

Ein roter Punkt auf der Schaltfläche zeigt ein Update an: Die App prüft das bei jedem Start. Klicken Sie auf **Aktualisieren**: Die App aktualisiert yt-dlp, FFmpeg und Deno und danach sich selbst. Sie lädt die neueste hier veröffentlichte Version herunter, prüft die Datei, installiert sie und öffnet sich wieder. Nutzen Sie diese Schaltfläche auch, wenn YouTube etwas verändert hat. Vor Version 1.4.0 starten Sie das neue Setup: Es ersetzt die App und startet sie neu. Ihre Einstellungen bleiben erhalten.

## „Melden Sie sich an, um zu bestätigen, dass Sie kein Bot sind“

YouTube zeigt diese Meldung, wenn es Ihrer Internetverbindung misstraut. Standardmäßig (Erweiterte Optionen > YouTube-Sitzung > **Automatisch**) versucht die App der Reihe nach:

1. Browser auf diesem PC, die bereits bei YouTube angemeldet sind: Zen, Chrome, Edge, Brave, Firefox, Opera, Vivaldi, LibreWolf, Floorp, Waterfox;
2. das in der App angemeldete Konto;
3. ohne Konto. Wenn nichts funktioniert, bietet sie **Bei YouTube anmelden** an: Die offizielle Google-Seite öffnet sich in einem Fenster der App, die das Passwort nicht sieht.

Neuere Versionen von Chrome, Edge und Brave verschlüsseln ihre Cookies nur für sich selbst: Die App überspringt sie, wenn sie sie nicht lesen kann. Zen und Firefox funktionieren gut.

Die Sitzung der App bleibt auf diesem PC und wird mit **YouTube: abmelden** gelöscht. Google kann sie trotzdem beenden (Passwort geändert, Sicherheit).

Downloads sind dann mit diesem Konto verknüpft, das YouTube bei Missbrauch einschränken oder sperren kann: Ein Zweitkonto ist besser. Die Anmeldung löst die meisten Fälle, aber YouTube kann eine Verbindung immer ablehnen (VPN, zu viele Anfragen).

## Funktionen

- Link zu einem Video, einer Playlist oder einem Kanal, oder YouTube-Suche nach Wörtern (15 Ergebnisse). Strg+V an beliebiger Stelle fügt den Link ein und analysiert ihn. Ein kopierter YouTube-Link wird erkannt, wenn Sie zur App zurückkehren.
- Vorschau: Vorschaubild, Dauer, Kanal, beste verfügbare Qualität und geschätzte Gesamtgröße je nach Auswahl (Video oder Playlist).
- Playlist: Liste mit Kontrollkästchen, Filter, Alle / Keine / Umkehren, eigener Ordner und Nummerierung (`001 - Titel`). Bereits heruntergeladene Videos sind gekennzeichnet und nicht angekreuzt. „Nur dieses Video“ für einen Link, der beides enthält.
- **Video**: 360p bis 4K, MP4 / MKV / WEBM, Modus „Maximale Kompatibilität“ (H.264/AAC).
- **Audio**: MP3, M4A, OPUS, FLAC, WAV oder Original, 128 bis 320 kb/s.
- Erweiterte Optionen: eingebettetes Vorschaubild und Metadaten, Kapitel, Untertitel, Entfernen von Sponsoren (SponsorBlock, nicht bei Ausschnitten), Originaldatum, Vorlage für Dateinamen, YouTube-Sitzung (private oder altersbeschränkte Videos), Tempolimit, parallele Fragmente, Anzahl gleichzeitiger Downloads, genauer Ausschnitt (Anfang → Ende).
- Eine vorhandene Datei wird nie überschrieben: Die neue heißt `Titel (2)`.
- Seite mit mehreren Videos: Nur die angekreuzten werden heruntergeladen.
- Warteschlange: Fortschritt, Geschwindigkeit und Restzeit für jedes Video; Countdown für die ganze Warteschlange, der sich beim Hinzufügen oder Abbrechen anpasst; abbrechen, erneut versuchen (einzeln oder alle Fehler), Datei oder Ordner öffnen. Fortschritt in der Taskleiste. Was nicht fertig war, wird beim nächsten Start angeboten.
- Der PC geht nicht von selbst in den Energiesparmodus, solange ein Download läuft (der Bildschirm darf ausgehen).
- Die Einstellungen werden gespeichert.

## Selbst kompilieren

Sie brauchen Rust und tauri-cli (`cargo install tauri-cli --version "^2"`).

```powershell
cargo tauri build
```

Das Installationsprogramm wird in `target\release\bundle\nsis\` erstellt. Der Code liegt in `src\` (Rust-Backend) und `ui\` (HTML/CSS/JS-Oberfläche, Übersetzungen in `ui\i18n.js`). Tests: `cargo test` (ffmpeg muss im PATH sein).

## Lizenz und Nutzung

Code unter MIT-Lizenz (siehe `LICENSE`). yt-dlp, FFmpeg und Deno werden von ihren eigenen Websites heruntergeladen und behalten ihre eigenen Lizenzen.

Dieses Projekt steht in keiner Verbindung zu YouTube oder Google. Laden Sie nur herunter, wozu Sie berechtigt sind.
