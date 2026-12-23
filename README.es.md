# YoutubeDL Studio

[Français](README.md) · [English](README.en.md) · **Español** · [Deutsch](README.de.md) · [Português](README.pt.md)

Aplicación de escritorio para Windows (Rust + Tauri) que descarga vídeos y audio de YouTube en tu PC, con **yt-dlp**.

> El código de este proyecto está escrito por [Claude](https://claude.com), la IA de Anthropic.

**[⬇ Descargar la última versión](https://github.com/Clyx978/youtubedl-studio/releases/latest)** · Windows 10 y 11, 64 bits

![La app con un vídeo analizado y una cola de descargas](captures/accueil-es.png)

| Una lista | Opciones avanzadas |
|---|---|
| ![Vídeos de una lista con casillas](captures/playlist-es.png) | ![Opciones avanzadas: miniatura, subtítulos, fragmento…](captures/options-es.png) |

*Vídeos de las capturas: [NASA](https://www.nasa.gov). La NASA no respalda este proyecto ni a su autor.*

## Instalar

Descarga el Setup de la última versión en la página **[Releases](https://github.com/Clyx978/youtubedl-studio/releases/latest)** y ejecútalo (Windows 10/11, 64 bits). No está firmado: si Windows muestra «Windows protegió su PC», haz clic en «Más información» y luego en «Ejecutar de todas formas». No hay que instalar nada más a mano ni hacen falta permisos de administrador: la app se instala para el usuario actual.

- El instalador añade la app al menú Inicio y a «Aplicaciones instaladas» (desinstalación limpia).
- WebView2 se instala automáticamente si falta (Windows 11 ya lo incluye).
- **En el primer inicio**, la app descarga sus componentes (~190 MB, una sola vez) en `%LOCALAPPDATA%\local.youtubedl.studio\bin`:
  - **yt-dlp**: el motor de descarga
  - **FFmpeg**: unión de audio/vídeo, conversión y corte
  - **Deno**: runtime de JavaScript que exige YouTube

Hace falta internet, tanto para este primer inicio como para descargar. Si se borra un componente, la app lo vuelve a descargar en el siguiente inicio. Para eliminarlo todo, desinstala la app y borra la carpeta `%LOCALAPPDATA%\local.youtubedl.studio`.

## Idiomas

Francés, inglés, español, alemán y portugués. La app usa el idioma de Windows, y puedes cambiarlo con el menú de arriba.

## Actualizar

Un punto rojo en el botón indica que hay una actualización: la app lo comprueba cada vez que se abre. Haz clic en **Actualizar**: la app actualiza yt-dlp, FFmpeg y Deno, y después se actualiza a sí misma. Descarga la última versión publicada aquí, comprueba el archivo, la instala y se vuelve a abrir. Usa también este botón si YouTube rompe algo. Antes de la versión 1.4.0, ejecuta el nuevo Setup: sustituye la app y la reinicia. Tus ajustes se conservan.

## «Inicia sesión para confirmar que no eres un bot»

YouTube muestra este mensaje cuando desconfía de tu conexión a internet. Por defecto (Opciones avanzadas > Sesión de YouTube > **Automático**), la app prueba en este orden:

1. los navegadores de este PC con sesión iniciada en YouTube: Zen, Chrome, Edge, Brave, Firefox, Opera, Vivaldi, LibreWolf, Floorp, Waterfox;
2. la cuenta conectada en la app;
3. sin cuenta. Si nada funciona, propone **Iniciar sesión en YouTube**: la página oficial de Google se abre en una ventana de la app, que no ve la contraseña.

Las versiones recientes de Chrome, Edge y Brave cifran sus cookies solo para ellos: la app los omite cuando no puede leerlas. Zen y Firefox funcionan bien.

La sesión de la app se queda en este PC y se borra con **YouTube: cerrar sesión**. Aun así, Google puede cerrarla (cambio de contraseña, seguridad).

Las descargas quedan entonces vinculadas a esa cuenta, que YouTube puede limitar o suspender en caso de abuso: mejor una cuenta secundaria. Iniciar sesión resuelve la mayoría de los casos, pero YouTube siempre puede rechazar una conexión (VPN, demasiadas solicitudes).

## Funciones

- Enlace a un vídeo, una lista o un canal, o búsqueda en YouTube por palabras (15 resultados). Ctrl+V en cualquier lugar pega y analiza el enlace. Un enlace de YouTube copiado se detecta al volver a la app.
- Vista previa: miniatura, duración, canal, mejor calidad disponible y tamaño total estimado según tus opciones (vídeo o lista).
- Lista: casillas, filtro, Todo / Nada / Invertir, carpeta propia y numeración (`001 - Título`). Los vídeos ya descargados se señalan y quedan desmarcados. «Solo este vídeo» para un enlace que contiene ambos.
- **Vídeo**: de 360p a 4K, MP4 / MKV / WEBM, modo «Compatibilidad máxima» (H.264/AAC).
- **Audio**: MP3, M4A, OPUS, FLAC, WAV u original, de 128 a 320 kb/s.
- Opciones avanzadas: miniatura y metadatos incluidos, capítulos, subtítulos, eliminación de patrocinios (SponsorBlock, salvo en fragmentos), fecha original, plantilla de nombre, sesión de YouTube (vídeos privados o con restricción de edad), límite de velocidad, fragmentos en paralelo, número de descargas simultáneas, fragmento preciso (inicio → fin).
- Un archivo que ya existe nunca se sobrescribe: el nuevo se llama `Título (2)`.
- Página con varios vídeos: solo se descargan los que marcas.
- Cola: progreso, velocidad y tiempo restante de cada vídeo; cuenta atrás de toda la cola, que se adapta cuando añades o cancelas; cancelar, reintentar (uno a uno o todos los fallos), abrir el archivo o la carpeta. Progreso en la barra de tareas. Lo que no había terminado se propone al abrir de nuevo la app.
- El PC no se suspende solo mientras haya una descarga en curso (la pantalla puede apagarse).
- Los ajustes se recuerdan.

## Compilar

Hacen falta Rust y tauri-cli (`cargo install tauri-cli --version "^2"`).

```powershell
cargo tauri build
```

El instalador se crea en `target\release\bundle\nsis\`. El código está en `src\` (backend en Rust) y `ui\` (interfaz HTML/CSS/JS, traducciones en `ui\i18n.js`). Pruebas: `cargo test` (necesita ffmpeg en el PATH).

## Licencia y uso

Código con licencia MIT (ver `LICENSE`). yt-dlp, FFmpeg y Deno se descargan de sus propios sitios y conservan sus licencias.

Este proyecto no está afiliado a YouTube ni a Google. Descarga solo lo que tengas derecho a descargar.
