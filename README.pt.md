# YoutubeDL Studio

[Français](README.md) · [English](README.en.md) · [Español](README.es.md) · [Deutsch](README.de.md) · **Português**

Aplicativo de desktop para Windows (Rust + Tauri) que baixa vídeos e áudio do YouTube no seu PC, com o **yt-dlp**.

> O código deste projeto é escrito pelo [Claude](https://claude.com), a IA da Anthropic.

**[⬇ Baixar a versão mais recente](https://github.com/Clyx978/youtubedl-studio/releases/latest)** · Windows 10 e 11, 64 bits

![O app com um vídeo analisado e uma fila de downloads](captures/accueil-pt.png)

| Uma playlist | Opções avançadas |
|---|---|
| ![Vídeos de uma playlist com caixas de seleção](captures/playlist-pt.png) | ![Opções avançadas: miniatura, legendas, trecho…](captures/options-pt.png) |

*Vídeos das capturas: [NASA](https://www.nasa.gov). A NASA não endossa este projeto nem seu autor.*

## Instalar

Baixe o Setup da última versão na página **[Releases](https://github.com/Clyx978/youtubedl-studio/releases/latest)** e execute-o (Windows 10/11, 64 bits). Ele não é assinado: se o Windows mostrar “O Windows protegeu o computador”, clique em “Mais informações” e depois em “Executar assim mesmo”. Não é preciso instalar mais nada à mão nem ter direitos de administrador: o app é instalado para o usuário atual.

- O instalador adiciona o app ao menu Iniciar e a “Aplicativos instalados” (desinstalação limpa).
- O WebView2 é instalado automaticamente se faltar (o Windows 11 já o inclui).
- **Na primeira abertura**, o app baixa seus componentes (~190 MB, uma única vez) em `%LOCALAPPDATA%\local.youtubedl.studio\bin`:
  - **yt-dlp**: o motor de download
  - **FFmpeg**: união de áudio/vídeo, conversão e corte
  - **Deno**: runtime JavaScript exigido pelo YouTube

É preciso ter internet, tanto para essa primeira abertura quanto para baixar. Se um componente for apagado, o app o baixa de novo na próxima abertura. Para remover tudo, desinstale o app e apague a pasta `%LOCALAPPDATA%\local.youtubedl.studio`.

## Idiomas

Francês, inglês, espanhol, alemão e português. O app usa o idioma do Windows, e você pode mudá-lo no menu do topo.

## Atualizar

Um ponto vermelho no botão indica uma atualização: o app verifica a cada abertura. Clique em **Atualizar**: o app atualiza o yt-dlp, o FFmpeg e o Deno e depois a si mesmo. Ele baixa a última versão publicada aqui, verifica o arquivo, instala e reabre. Use também esse botão se o YouTube quebrar algo. Antes da versão 1.4.0, execute o novo Setup: ele substitui o app e o reinicia. Suas configurações são mantidas.

## “Faça login para confirmar que você não é um robô”

O YouTube mostra essa mensagem quando desconfia da sua conexão com a internet. Por padrão (Opções avançadas > Sessão do YouTube > **Automático**), o app tenta nesta ordem:

1. os navegadores deste PC já conectados ao YouTube: Zen, Chrome, Edge, Brave, Firefox, Opera, Vivaldi, LibreWolf, Floorp, Waterfox;
2. a conta conectada no app;
3. sem conta. Se nada funcionar, ele oferece **Entrar no YouTube**: a página oficial do Google abre em uma janela do app, que não vê a senha.

As versões recentes do Chrome, Edge e Brave criptografam os cookies só para eles: o app os pula quando não consegue lê-los. Zen e Firefox funcionam bem.

A sessão do app fica neste PC e é apagada com **YouTube: sair**. Mesmo assim, o Google pode encerrá-la (senha alterada, segurança).

Os downloads ficam então ligados a essa conta, que o YouTube pode limitar ou suspender em caso de abuso: prefira uma conta secundária. Entrar resolve a maioria dos casos, mas o YouTube sempre pode recusar uma conexão (VPN, pedidos demais).

## Funções

- Link de um vídeo, uma playlist ou um canal, ou busca no YouTube por palavras (15 resultados). Ctrl+V em qualquer lugar cola e analisa o link. Um link do YouTube copiado é detectado quando você volta ao app.
- Prévia: miniatura, duração, canal, melhor qualidade disponível e tamanho total estimado conforme suas escolhas (vídeo ou playlist).
- Playlist: lista com caixas de seleção, filtro, Tudo / Nada / Inverter, pasta própria e numeração (`001 - Título`). Os vídeos já baixados são sinalizados e ficam desmarcados. “Só este vídeo” para um link que contém os dois.
- **Vídeo**: de 360p a 4K, MP4 / MKV / WEBM, modo “Compatibilidade máxima” (H.264/AAC).
- **Áudio**: MP3, M4A, OPUS, FLAC, WAV ou original, de 128 a 320 kb/s.
- Opções avançadas: miniatura e metadados incluídos, capítulos, legendas, corte de patrocínios (SponsorBlock, exceto em trechos), data original, modelo de nome de arquivo, sessão do YouTube (vídeos privados ou com restrição de idade), limite de velocidade, fragmentos em paralelo, número de downloads simultâneos, trecho preciso (início → fim).
- Um arquivo existente nunca é sobrescrito: o novo se chama `Título (2)`.
- Página com vários vídeos: só os que você marca são baixados.
- Fila: progresso, velocidade e tempo restante de cada vídeo; contagem regressiva da fila inteira, que acompanha o que você adiciona ou cancela; cancelar, tentar de novo (um a um ou todas as falhas), abrir o arquivo ou a pasta. Progresso na barra de tarefas. O que não tinha terminado é oferecido na próxima abertura.
- O PC não entra em suspensão sozinho enquanto houver um download em andamento (a tela pode se apagar).
- As configurações são lembradas.

## Compilar

É preciso ter Rust e tauri-cli (`cargo install tauri-cli --version "^2"`).

```powershell
cargo tauri build
```

O instalador é criado em `target\release\bundle\nsis\`. O código está em `src\` (backend em Rust) e `ui\` (interface HTML/CSS/JS, traduções em `ui\i18n.js`). Testes: `cargo test` (precisa do ffmpeg no PATH).

## Licença e uso

Código sob licença MIT (veja `LICENSE`). yt-dlp, FFmpeg e Deno são baixados de seus próprios sites e mantêm suas próprias licenças.

Este projeto não é afiliado ao YouTube nem ao Google. Baixe apenas o que você tem o direito de baixar.
