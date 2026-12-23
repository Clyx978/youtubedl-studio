# YoutubeDL Studio

**Français** · [English](README.en.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Português](README.pt.md)

Application de bureau (Rust + Tauri) pour télécharger des vidéos et de l'audio YouTube en local, avec **yt-dlp**.

> Le code de ce projet est fait par [Claude](https://claude.com), l'IA d'Anthropic.

**[⬇ Télécharger la dernière version](https://github.com/Clyx978/youtubedl-studio/releases/latest)** · Windows 10 et 11, 64 bits

![L'app avec une vidéo analysée et une file de téléchargements en cours](captures/accueil.png)

| Une playlist | Les options avancées |
|---|---|
| ![Liste des vidéos d'une playlist avec cases à cocher](captures/playlist.png) | ![Options avancées : miniature, sous-titres, extrait…](captures/options.png) |

*Vidéos des captures : [NASA](https://www.nasa.gov). La NASA ne soutient ni ce projet ni son auteur.*

## Installer

Téléchargez le Setup de la dernière version dans la page **[Releases](https://github.com/Clyx978/youtubedl-studio/releases/latest)**, puis lancez-le. Il n'est pas signé : si Windows affiche « Windows a protégé votre ordinateur », cliquez sur « Informations complémentaires » puis « Exécuter quand même ». Rien d'autre n'est à installer à la main, et pas besoin des droits administrateur : l'app s'installe pour l'utilisateur courant.

- L'installateur ajoute l'app dans le menu Démarrer et dans « Applications installées » (désinstallation propre).
- WebView2 est installé automatiquement s'il manque (il est déjà présent sur Windows 11).
- **Au premier lancement**, l'app télécharge ses composants (~190 Mo, une seule fois) dans `%LOCALAPPDATA%\local.youtubedl.studio\bin` :
  - **yt-dlp** : le moteur de téléchargement
  - **FFmpeg** : fusion audio/vidéo, conversion, découpage
  - **Deno** : runtime JavaScript exigé par YouTube

Internet est nécessaire, pour ce premier lancement comme pour télécharger. Le bouton **Mettre à jour** met à jour yt-dlp, FFmpeg, Deno et l'app : utilisez-le si YouTube casse quelque chose.

Si un composant est supprimé, l'app le retélécharge au démarrage suivant. Pour tout effacer, désinstallez puis supprimez le dossier `%LOCALAPPDATA%\local.youtubedl.studio`.

## Langues

Français, anglais, espagnol, allemand et portugais. L'app prend la langue de Windows, et le menu en haut permet d'en changer.

## Mettre à jour l'app

Un point rouge sur le bouton signale une mise à jour : l'app vérifie à chaque lancement. Depuis la version 1.4.0, cliquez sur **Mettre à jour** : l'app télécharge la dernière version publiée ici, vérifie le fichier, l'installe et se rouvre. Avant la 1.4.0, lancez le nouveau Setup : il remplace l'app sur place puis la relance, sans question. Les réglages et les composants sont conservés. Terminez vos téléchargements avant : l'app est fermée pendant la mise à jour.

## « Connectez-vous pour confirmer que vous n'êtes pas un robot »

YouTube affiche ce message quand il se méfie de votre connexion internet. Par défaut (Options avancées > Session YouTube > **Automatique**), l'app essaie dans l'ordre :

1. les navigateurs de ce PC déjà connectés à YouTube : Zen, Chrome, Edge, Brave, Firefox, Opera, Vivaldi, LibreWolf, Floorp, Waterfox ;
2. le compte connecté dans l'app ;
3. sans compte. Si rien ne marche, elle propose **Se connecter à YouTube** : la page officielle de Google s'ouvre dans une fenêtre de l'app, qui ne voit pas le mot de passe.

Les versions récentes de Chrome, Edge et Brave chiffrent leurs cookies pour eux seuls : l'app les saute quand elle ne peut pas les lire. Zen et Firefox fonctionnent bien.

La session de l'app reste sur ce PC et s'efface avec **YouTube : se déconnecter**. Google exige que YouTube soit ouvert de temps en temps pour renouveler une session : l'app le fait seule, dans une fenêtre invisible, avant de s'en servir. Google peut quand même la fermer (mot de passe changé, sécurité).

Les téléchargements sont alors liés à ce compte, que YouTube peut limiter ou suspendre en cas d'abus : préférez un compte secondaire. Se connecter débloque la plupart des cas, mais YouTube peut toujours refuser une connexion (VPN, trop de demandes).

## Fonctions

- Lien vers une vidéo, une playlist ou une chaîne, ou recherche YouTube par mots (15 résultats). Ctrl+V n'importe où colle et analyse le lien. Un lien YouTube copié est détecté quand vous revenez dans l'app.
- Aperçu : miniature, durée, chaîne, qualité maximale disponible, et taille totale estimée selon les choix (vidéo ou playlist).
- Playlist : liste avec cases à cocher, filtre, Tout / Aucun / Inverser, dossier dédié et numérotation (`001 - Titre`). Les vidéos déjà téléchargées sont marquées et décochées. « Seulement cette vidéo » pour un lien qui contient les deux.
- **Vidéo** : qualité de 360p à 4K, format MP4 / MKV / WEBM, mode « Compatibilité maximale » (H.264/AAC).
- **Audio** : MP3, M4A, OPUS, FLAC, WAV ou original, débit de 128 à 320 kb/s.
- Options avancées : miniature et métadonnées intégrées, chapitres, sous-titres (langues au choix), suppression des sponsors (SponsorBlock, sauf dans un extrait), date d'origine, modèle de nom de fichier, session YouTube (vidéos privées ou avec limite d'âge), limite de vitesse, fragments parallèles, nombre de téléchargements simultanés, extrait précis (début → fin).
- Un fichier déjà présent n'est jamais écrasé : le nouveau s'appelle `Titre (2)`.
- Page avec plusieurs vidéos : seules celles que vous cochez sont téléchargées.
- File d'attente : progression, vitesse et temps restant de chaque vidéo ; compte à rebours de toute la file, qui suit vos ajouts et annulations ; annulation, réessai (un par un ou tous les échecs), ouverture du fichier ou du dossier. Avancement dans la barre des tâches. Ce qui n'était pas terminé est proposé au lancement suivant.
- Le PC ne se met pas en veille tout seul tant qu'un téléchargement est en cours (l'écran peut s'éteindre).
- Bouton « Mettre à jour » pour l'app, yt-dlp, FFmpeg et Deno (à utiliser si YouTube casse quelque chose).
- Les réglages sont mémorisés.

## Recompiler

Il faut Rust et tauri-cli (`cargo install tauri-cli --version "^2"`).

```powershell
cargo tauri build
```

L'installateur est créé dans `target\release\bundle\nsis\`. Le code est dans `src\` (backend Rust : `main.rs`, `session.rs`, `trim.rs`) et `ui\` (interface HTML/CSS/JS, traductions dans `i18n.js`). Tests : `cargo test` (il faut ffmpeg dans le PATH).

## Licence et usage

Code sous licence MIT (voir `LICENSE`). yt-dlp, FFmpeg et Deno sont téléchargés depuis leurs sites et gardent leurs propres licences.

Ce projet n'est pas affilié à YouTube ni à Google. Ne téléchargez que ce que vous avez le droit de télécharger.
