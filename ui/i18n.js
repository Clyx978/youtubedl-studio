"use strict";

// ---------------------------------------------------------------------------
// Langues de l'app
// ---------------------------------------------------------------------------
// Le texte français sert de clé, y compris pour les messages du moteur Rust.
// {0}, {1}… : valeurs insérées. Colonnes : anglais, espagnol, allemand, portugais.

const LANGS = ["fr", "en", "es", "de", "pt"];
const TR = {
  // En-tête
  "Vidéos et musique, en local, sans pub.": ["Videos and music, saved locally, no ads.", "Vídeos y música, en tu PC, sin anuncios.", "Videos und Musik, lokal, ohne Werbung.", "Vídeos e música, no seu PC, sem anúncios."],
  "Langue": ["Language", "Idioma", "Sprache", "Idioma"],
  "Se connecter à YouTube": ["Sign in to YouTube", "Iniciar sesión en YouTube", "Bei YouTube anmelden", "Entrar no YouTube"],
  "YouTube : se déconnecter": ["YouTube: sign out", "YouTube: cerrar sesión", "YouTube: abmelden", "YouTube: sair"],
  "Mettre à jour": ["Update", "Actualizar", "Aktualisieren", "Atualizar"],
  "Mettre à jour yt-dlp, FFmpeg, Deno et l'app": ["Update yt-dlp, FFmpeg, Deno and the app", "Actualizar yt-dlp, FFmpeg, Deno y la app", "yt-dlp, FFmpeg, Deno und die App aktualisieren", "Atualizar yt-dlp, FFmpeg, Deno e o app"],
  "{0} introuvable": ["{0} not found", "{0} no encontrado", "{0} nicht gefunden", "{0} não encontrado"],
  "Pas de runtime JS": ["No JS runtime", "Sin runtime JS", "Keine JS-Laufzeit", "Sem runtime JS"],
  "Runtime JavaScript utilisé par yt-dlp pour YouTube": ["JavaScript runtime used by yt-dlp for YouTube", "Runtime de JavaScript que yt-dlp usa para YouTube", "JavaScript-Laufzeit, die yt-dlp für YouTube verwendet", "Runtime JavaScript usado pelo yt-dlp para o YouTube"],

  // Lien
  "Lien détecté dans le presse-papiers :": ["Link found in the clipboard:", "Enlace detectado en el portapapeles:", "Link in der Zwischenablage gefunden:", "Link encontrado na área de transferência:"],
  "Utiliser": ["Use it", "Usar", "Verwenden", "Usar"],
  "Ignorer": ["Dismiss", "Ignorar", "Ignorieren", "Ignorar"],
  "Lien YouTube ou mots à chercher…": ["YouTube link or words to search…", "Enlace de YouTube o búsqueda…", "YouTube-Link oder Suchbegriffe…", "Link do YouTube ou busca…"],
  "Coller (Ctrl+V)": ["Paste (Ctrl+V)", "Pegar (Ctrl+V)", "Einfügen (Strg+V)", "Colar (Ctrl+V)"],
  "Analyser": ["Analyze", "Analizar", "Analysieren", "Analisar"],
  "Collez un lien pour commencer": ["Paste a link to get started", "Pega un enlace para empezar", "Fügen Sie einen Link ein, um zu beginnen", "Cole um link para começar"],
  "Astuce : appuyez sur": ["Tip: press", "Consejo: pulsa", "Tipp: Drücken Sie", "Dica: pressione"],
  "Ctrl": ["Ctrl", "Ctrl", "Strg", "Ctrl"],
  "n'importe où dans l'app.": ["anywhere in the app.", "en cualquier lugar de la app.", "an beliebiger Stelle in der App.", "em qualquer lugar do app."],
  "Ce n'est pas un lien valide (il doit commencer par http).": ["This is not a valid link (it must start with http).", "No es un enlace válido (debe empezar por http).", "Das ist kein gültiger Link (er muss mit http beginnen).", "Este link não é válido (deve começar com http)."],
  "Le presse-papiers est vide.": ["The clipboard is empty.", "El portapapeles está vacío.", "Die Zwischenablage ist leer.", "A área de transferência está vazia."],
  "La recherche a échoué": ["The search failed", "La búsqueda ha fallado", "Die Suche ist fehlgeschlagen", "A busca falhou"],
  "Résultats pour « {0} »": ["Results for “{0}”", "Resultados de «{0}»", "Ergebnisse für „{0}“", "Resultados para “{0}”"],
  "Impossible d'analyser ce lien": ["This link could not be analyzed", "No se pudo analizar este enlace", "Dieser Link konnte nicht analysiert werden", "Não foi possível analisar este link"],

  // Aperçu
  "Jusqu'à {0}": ["Up to {0}", "Hasta {0}", "Bis zu {0}", "Até {0}"],
  "vidéos": ["videos", "vídeos", "Videos", "vídeos"],
  "{0} vidéos": ["{0} videos", "{0} vídeos", "{0} Videos", "{0} vídeos"],
  "{0} au total": ["{0} in total", "{0} en total", "{0} insgesamt", "{0} no total"],
  "Déjà téléchargée": ["Already downloaded", "Ya descargado", "Bereits heruntergeladen", "Já baixado"],
  "la vidéo entière est d'abord téléchargée (≈ {0})": ["the whole video is downloaded first (≈ {0})", "primero se descarga el vídeo entero (≈ {0})", "zuerst wird das ganze Video geladen (≈ {0})", "o vídeo inteiro é baixado primeiro (≈ {0})"],
  "yt-dlp démarre mais reste figé, avant même de contacter le site. Redémarrez l'ordinateur, puis réessayez. Si cela continue, autorisez YoutubeDL Studio dans votre antivirus.": ["yt-dlp starts but stays frozen, before even contacting the site. Restart your computer, then try again. If it continues, allow YoutubeDL Studio in your antivirus.", "yt-dlp arranca pero se queda bloqueado, antes incluso de contactar con el sitio. Reinicia el ordenador y vuelve a intentarlo. Si continúa, autoriza YoutubeDL Studio en tu antivirus.", "yt-dlp startet, bleibt aber hängen, noch bevor die Website kontaktiert wird. Starten Sie den Computer neu und versuchen Sie es erneut. Falls es weiterhin auftritt, erlauben Sie YoutubeDL Studio in Ihrem Virenschutz.", "O yt-dlp inicia, mas fica travado antes mesmo de contatar o site. Reinicie o computador e tente de novo. Se continuar, autorize o YoutubeDL Studio no seu antivírus."],
  "Le site ne répond plus depuis deux minutes. Vérifiez votre connexion et coupez votre VPN si vous en avez un, puis réessayez.": ["The site has not responded for two minutes. Check your connection and turn off your VPN if you have one, then try again.", "El sitio no responde desde hace dos minutos. Comprueba tu conexión y desactiva tu VPN si tienes una, y vuelve a intentarlo.", "Die Website antwortet seit zwei Minuten nicht. Prüfen Sie Ihre Verbindung, schalten Sie ein eventuelles VPN aus und versuchen Sie es erneut.", "O site não responde há dois minutos. Verifique sua conexão e desative sua VPN, se tiver uma, e tente de novo."],
  "L'analyse continue… Une grande playlist ou une connexion lente prend plus de temps.": ["Still analyzing… A large playlist or a slow connection takes longer.", "El análisis continúa… Una lista grande o una conexión lenta tarda más.", "Die Analyse läuft noch… Eine große Playlist oder eine langsame Verbindung braucht länger.", "A análise continua… Uma playlist grande ou uma conexão lenta demora mais."],
  "Ce site reçoit trop de demandes de votre connexion. Attendez quelques minutes, puis réessayez.": ["This site is getting too many requests from your connection. Wait a few minutes, then try again.", "Este sitio recibe demasiadas solicitudes de tu conexión. Espera unos minutos y vuelve a intentarlo.", "Diese Website erhält zu viele Anfragen von Ihrer Verbindung. Warten Sie einige Minuten und versuchen Sie es erneut.", "Este site está recebendo pedidos demais da sua conexão. Espere alguns minutos e tente de novo."],
  "Cette vidéo n'est pas disponible dans votre pays. Si vous utilisez un VPN, essayez sans.": ["This video is not available in your country. If you use a VPN, try without it.", "Este vídeo no está disponible en tu país. Si usas una VPN, prueba sin ella.", "Dieses Video ist in Ihrem Land nicht verfügbar. Wenn Sie ein VPN verwenden, versuchen Sie es ohne.", "Este vídeo não está disponível no seu país. Se você usa uma VPN, tente sem ela."],
  "Cette vidéo n'est pas encore diffusée. Réessayez une fois la diffusion terminée.": ["This video has not aired yet. Try again once the broadcast is over.", "Este vídeo aún no se ha emitido. Vuelve a intentarlo cuando termine la emisión.", "Dieses Video wurde noch nicht ausgestrahlt. Versuchen Sie es nach Ende der Ausstrahlung erneut.", "Este vídeo ainda não foi exibido. Tente de novo quando a transmissão terminar."],
  "Vidéo ou playlist introuvable : elle a sans doute été supprimée, ou le lien est incomplet.": ["Video or playlist not found: it was probably removed, or the link is incomplete.", "Vídeo o lista no encontrados: probablemente se eliminaron, o el enlace está incompleto.", "Video oder Playlist nicht gefunden: wahrscheinlich gelöscht, oder der Link ist unvollständig.", "Vídeo ou playlist não encontrado: provavelmente foi removido, ou o link está incompleto."],
  "Tout charger": ["Load all", "Cargar todo", "Alle laden", "Carregar tudo"],
  "Chargement…": ["Loading…", "Cargando…", "Wird geladen…", "Carregando…"],
  "{0} vidéos chargées": ["{0} videos loaded", "{0} vídeos cargados", "{0} Videos geladen", "{0} vídeos carregados"],
  "1 vidéo": ["1 video", "1 vídeo", "1 Video", "1 vídeo"],
  "vidéo": ["video", "vídeo", "Video", "vídeo"],
  "Le site ne répond plus, nouvel essai…": ["Site not responding, retrying…", "El sitio no responde, reintentando…", "Website antwortet nicht, neuer Versuch…", "O site não responde, tentando de novo…"],
  "Pas de sous-titres dans les langues demandées.": ["No subtitles in the languages you asked for.", "No hay subtítulos en los idiomas pedidos.", "Keine Untertitel in den gewünschten Sprachen.", "Sem legendas nos idiomas pedidos."],
  "Le site a refusé des sous-titres : réessayez plus tard si vous en avez besoin.": ["The site refused some subtitles: try again later if you need them.", "El sitio ha rechazado algunos subtítulos: vuelve a intentarlo más tarde si los necesitas.", "Die Website hat Untertitel verweigert: Versuchen Sie es später erneut, wenn Sie sie brauchen.", "O site recusou algumas legendas: tente de novo mais tarde se precisar delas."],
  "Accélère les sites qui envoient la vidéo en petits morceaux (HLS, DASH). Sans effet sur la plupart des vidéos YouTube, envoyées d'un bloc.": ["Speeds up sites that send the video in small pieces (HLS, DASH). No effect on most YouTube videos, which are sent in one piece.", "Acelera los sitios que envían el vídeo en trozos pequeños (HLS, DASH). Sin efecto en la mayoría de los vídeos de YouTube, que se envían enteros.", "Beschleunigt Websites, die das Video in kleinen Teilen senden (HLS, DASH). Ohne Wirkung bei den meisten YouTube-Videos, die am Stück gesendet werden.", "Acelera os sites que enviam o vídeo em pequenos pedaços (HLS, DASH). Sem efeito na maioria dos vídeos do YouTube, enviados inteiros."],
  "Sans le reste de la playlist": ["Without the rest of the playlist", "Sin el resto de la lista", "Ohne den Rest der Playlist", "Sem o resto da playlist"],
  "Seulement cette vidéo": ["Only this video", "Solo este vídeo", "Nur dieses Video", "Só este vídeo"],
  "Filtrer…": ["Filter…", "Filtrar…", "Filtern…", "Filtrar…"],
  "Tout": ["All", "Todo", "Alle", "Tudo"],
  "Aucun": ["None", "Nada", "Keine", "Nada"],
  "Inverser": ["Invert", "Invertir", "Umkehren", "Inverter"],
  "Dossier dédié": ["Separate folder", "Carpeta propia", "Eigener Ordner", "Pasta própria"],
  "Au nom de la playlist": ["Named after the playlist", "Con el nombre de la lista", "Mit dem Namen der Playlist", "Com o nome da playlist"],
  "Numéroter": ["Numbering", "Numerar", "Nummerieren", "Numerar"],
  "001 - Titre…": ["001 - Title…", "001 - Título…", "001 - Titel…", "001 - Título…"],
  "Aucun résultat": ["No results", "Sin resultados", "Keine Ergebnisse", "Nenhum resultado"],
  "{0} / {1} sélectionnées": ["{0} / {1} selected", "{0} / {1} seleccionados", "{0} / {1} ausgewählt", "{0} / {1} selecionados"],
  "Taille estimée :": ["Estimated size:", "Tamaño estimado:", "Geschätzte Größe:", "Tamanho estimado:"],
  "calcul plus précis en cours…": ["refining…", "afinando el cálculo…", "wird genauer berechnet…", "refinando o cálculo…"],

  // Réglages
  "Vidéo": ["Video", "Vídeo", "Video", "Vídeo"],
  "Audio seulement": ["Audio only", "Solo audio", "Nur Audio", "Só áudio"],
  "Qualité": ["Quality", "Calidad", "Qualität", "Qualidade"],
  "Meilleure": ["Best", "La mejor", "Beste", "Melhor"],
  "Format": ["Format", "Formato", "Format", "Formato"],
  "À résolution égale, préfère H.264 + AAC : lisible partout (TV, téléphone, montage). Au-dessus de 1080p, YouTube ne propose généralement que VP9 ou AV1.": ["At the same resolution, prefers H.264 + AAC, which plays everywhere (TV, phone, editing). Above 1080p, YouTube usually only offers VP9 or AV1.", "A igual resolución, prefiere H.264 + AAC, que se reproduce en todas partes (TV, móvil, edición). Por encima de 1080p, YouTube normalmente solo ofrece VP9 o AV1.", "Bevorzugt bei gleicher Auflösung H.264 + AAC, das überall läuft (TV, Handy, Schnitt). Über 1080p bietet YouTube meist nur VP9 oder AV1 an.", "Na mesma resolução, prefere H.264 + AAC, que toca em qualquer lugar (TV, celular, edição). Acima de 1080p, o YouTube geralmente só oferece VP9 ou AV1."],
  "Compatibilité maximale": ["Maximum compatibility", "Compatibilidad máxima", "Maximale Kompatibilität", "Compatibilidade máxima"],
  "H.264 / AAC quand il existe": ["H.264 / AAC when available", "H.264 / AAC si existe", "H.264 / AAC, wenn vorhanden", "H.264 / AAC quando existir"],
  "Format audio": ["Audio format", "Formato de audio", "Audioformat", "Formato de áudio"],
  "Original": ["Original", "Original", "Original", "Original"],
  "Qualité audio": ["Audio quality", "Calidad de audio", "Audioqualität", "Qualidade do áudio"],
  "Enregistrer dans": ["Save to", "Guardar en", "Speichern in", "Salvar em"],
  "Ouvrir": ["Open", "Abrir", "Öffnen", "Abrir"],
  "Parcourir…": ["Browse…", "Examinar…", "Durchsuchen…", "Procurar…"],
  "Pas disponible pour cette vidéo : la meilleure qualité inférieure sera prise": ["Not available for this video: the best lower quality will be used", "No disponible para este vídeo: se usará la mejor calidad inferior", "Für dieses Video nicht verfügbar: Die nächstniedrigere Qualität wird verwendet", "Não disponível para este vídeo: será usada a melhor qualidade inferior"],
  "Options avancées": ["Advanced options", "Opciones avanzadas", "Erweiterte Optionen", "Opções avançadas"],
  "Intégrer la miniature": ["Embed thumbnail", "Incluir la miniatura", "Vorschaubild einbetten", "Incluir a miniatura"],
  "Pochette dans le fichier": ["Cover art in the file", "Carátula en el archivo", "Cover in der Datei", "Capa dentro do arquivo"],
  "Métadonnées": ["Metadata", "Metadatos", "Metadaten", "Metadados"],
  "Titre, artiste, date…": ["Title, artist, date…", "Título, artista, fecha…", "Titel, Künstler, Datum…", "Título, artista, data…"],
  "Chapitres": ["Chapters", "Capítulos", "Kapitel", "Capítulos"],
  "Si la vidéo en a": ["If the video has any", "Si el vídeo los tiene", "Falls vorhanden", "Se o vídeo tiver"],
  "Couper les sponsors": ["Cut sponsors", "Quitar patrocinios", "Sponsoren entfernen", "Cortar patrocínios"],
  "Via SponsorBlock, sauf pour un extrait": ["Via SponsorBlock, not for clips", "Con SponsorBlock, salvo en fragmentos", "Über SponsorBlock, nicht bei Ausschnitten", "Via SponsorBlock, exceto em trechos"],
  "Sous-titres": ["Subtitles", "Subtítulos", "Untertitel", "Legendas"],
  "Intégrés à la vidéo": ["Embedded in the video", "Incluidos en el vídeo", "Im Video eingebettet", "Incluídas no vídeo"],
  "Contenu": ["Content", "Contenido", "Inhalt", "Conteúdo"],
  "Fichiers": ["Files", "Archivos", "Dateien", "Arquivos"],
  "Réseau": ["Network", "Red", "Netzwerk", "Rede"],
  "Date d'origine": ["Original date", "Fecha original", "Originaldatum", "Data original"],
  "Date du fichier = date de mise en ligne": ["File date = upload date", "Fecha del archivo = fecha de publicación", "Dateidatum = Datum des Uploads", "Data do arquivo = data de publicação"],
  "Langues des sous-titres": ["Subtitle languages", "Idiomas de los subtítulos", "Untertitelsprachen", "Idiomas das legendas"],
  "Nom des fichiers": ["File names", "Nombre de los archivos", "Dateinamen", "Nome dos arquivos"],
  "Titre": ["Title", "Título", "Titel", "Título"],
  "Titre [id]": ["Title [id]", "Título [id]", "Titel [id]", "Título [id]"],
  "Chaîne - Titre": ["Channel - Title", "Canal - Título", "Kanal - Titel", "Canal - Título"],
  "Date - Titre": ["Date - Title", "Fecha - Título", "Datum - Titel", "Data - Título"],
  "Session YouTube": ["YouTube session", "Sesión de YouTube", "YouTube-Sitzung", "Sessão do YouTube"],
  "Automatique : l'app utilise un navigateur déjà connecté à YouTube (Zen, Firefox…), sinon le compte connecté dans l'app.": ["Automatic: the app uses a browser already signed in to YouTube (Zen, Firefox…), otherwise the account signed in to the app.", "Automático: la app usa un navegador con sesión en YouTube (Zen, Firefox…) o, si no, la cuenta conectada en la app.", "Automatisch: Die App nutzt einen Browser, der bereits bei YouTube angemeldet ist (Zen, Firefox…), sonst das in der App angemeldete Konto.", "Automático: o app usa um navegador já conectado ao YouTube (Zen, Firefox…) ou, se não houver, a conta conectada no app."],
  "Limite de vitesse": ["Speed limit", "Límite de velocidad", "Tempolimit", "Limite de velocidade"],
  "ex. 5M (vide = illimitée)": ["e.g. 5M (empty = unlimited)", "ej. 5M (vacío = sin límite)", "z. B. 5M (leer = unbegrenzt)", "ex.: 5M (vazio = sem limite)"],
  "Fragments en parallèle": ["Parallel fragments", "Fragmentos en paralelo", "Parallele Fragmente", "Fragmentos em paralelo"],
  "Téléchargements simultanés": ["Simultaneous downloads", "Descargas simultáneas", "Gleichzeitige Downloads", "Downloads simultâneos"],
  "Extrait seulement": ["Clip only", "Solo un fragmento", "Nur ein Ausschnitt", "Só um trecho"],
  "Garde seulement cette partie, coupée précisément. Format 1:30 ou 1:02:03. Laissez vide pour tout garder. Les sponsors ne sont pas coupés dans un extrait.": ["Keeps only this part, cut precisely. Format 1:30 or 1:02:03. Leave empty to keep everything. Sponsors are not cut in a clip.", "Guarda solo esta parte, cortada con precisión. Formato 1:30 o 1:02:03. Déjalo vacío para guardarlo todo. En un fragmento no se quitan los patrocinios.", "Behält nur diesen Teil, genau geschnitten. Format 1:30 oder 1:02:03. Leer lassen, um alles zu behalten. In einem Ausschnitt werden Sponsoren nicht entfernt.", "Mantém só esta parte, com corte preciso. Formato 1:30 ou 1:02:03. Deixe vazio para manter tudo. Os patrocínios não são cortados em um trecho."],
  "Début (ex. 0:30)": ["Start (e.g. 0:30)", "Inicio (ej. 0:30)", "Anfang (z. B. 0:30)", "Início (ex.: 0:30)"],
  "Fin (ex. 2:15)": ["End (e.g. 2:15)", "Fin (ej. 2:15)", "Ende (z. B. 2:15)", "Fim (ex.: 2:15)"],
  "Automatique (conseillé)": ["Automatic (recommended)", "Automático (recomendado)", "Automatisch (empfohlen)", "Automático (recomendado)"],
  "Aucune": ["None", "Ninguna", "Keine", "Nenhuma"],
  "Compte connecté dans l'app": ["Account signed in to the app", "Cuenta conectada en la app", "In der App angemeldetes Konto", "Conta conectada no app"],
  "Compte de l'app (à connecter)": ["App account (not signed in)", "Cuenta de la app (sin conectar)", "App-Konto (nicht angemeldet)", "Conta do app (não conectada)"],
  "(souvent bloqué par Windows)": ["(often blocked by Windows)", "(Windows suele bloquearlo)", "(oft von Windows blockiert)", "(muitas vezes bloqueado pelo Windows)"],
  "Code fait par Claude (IA d'Anthropic).": ["Code written by Claude (Anthropic's AI).", "Código escrito por Claude (la IA de Anthropic).", "Code geschrieben von Claude (der KI von Anthropic).", "Código escrito pelo Claude (a IA da Anthropic)."],

  // Bouton de téléchargement
  "Télécharger": ["Download", "Descargar", "Herunterladen", "Baixar"],
  "Télécharger la vidéo": ["Download video", "Descargar el vídeo", "Video herunterladen", "Baixar o vídeo"],
  "Télécharger l'audio": ["Download audio", "Descargar el audio", "Audio herunterladen", "Baixar o áudio"],
  "Télécharger l'extrait {0} → {1}": ["Download clip {0} → {1}", "Descargar el fragmento {0} → {1}", "Ausschnitt {0} → {1} herunterladen", "Baixar o trecho {0} → {1}"],
  "fin": ["end", "fin", "Ende", "fim"],
  "Télécharger 1 vidéo": ["Download 1 video", "Descargar 1 vídeo", "1 Video herunterladen", "Baixar 1 vídeo"],
  "Télécharger {0} vidéos": ["Download {0} videos", "Descargar {0} vídeos", "{0} Videos herunterladen", "Baixar {0} vídeos"],
  "Télécharger 1 piste": ["Download 1 track", "Descargar 1 pista", "1 Titel herunterladen", "Baixar 1 faixa"],
  "Télécharger {0} pistes": ["Download {0} tracks", "Descargar {0} pistas", "{0} Titel herunterladen", "Baixar {0} faixas"],
  "Sélectionnez au moins une vidéo": ["Select at least one video", "Selecciona al menos un vídeo", "Wählen Sie mindestens ein Video aus", "Selecione pelo menos um vídeo"],
  "Audio original": ["Original audio", "Audio original", "Originalton", "Áudio original"],
  "meilleure qualité": ["best quality", "la mejor calidad", "beste Qualität", "melhor qualidade"],
  "Meilleure qualité": ["Best quality", "La mejor calidad", "Beste Qualität", "Melhor qualidade"],
  "Extrait : écrivez les temps comme 1:30 ou 1:02:03.": ["Clip: write times like 1:30 or 1:02:03.", "Fragmento: escribe los tiempos como 1:30 o 1:02:03.", "Ausschnitt: Schreiben Sie die Zeiten wie 1:30 oder 1:02:03.", "Trecho: escreva os tempos como 1:30 ou 1:02:03."],
  "Extrait : la fin doit être après le début.": ["Clip: the end must be after the start.", "Fragmento: el final debe ir después del inicio.", "Ausschnitt: Das Ende muss nach dem Anfang liegen.", "Trecho: o fim deve vir depois do início."],
  "Extrait : la vidéo ne dure que {0}.": ["Clip: the video is only {0} long.", "Fragmento: el vídeo solo dura {0}.", "Ausschnitt: Das Video dauert nur {0}.", "Trecho: o vídeo só dura {0}."],
  "Choisissez d'abord un dossier de destination.": ["Choose a destination folder first.", "Elige primero una carpeta de destino.", "Wählen Sie zuerst einen Zielordner.", "Escolha primeiro uma pasta de destino."],
  "Déjà dans la file d'attente.": ["Already in the queue.", "Ya está en la cola.", "Bereits in der Warteschlange.", "Já está na fila."],
  "{0} téléchargements ajoutés à la file": ["{0} downloads added to the queue", "{0} descargas añadidas a la cola", "{0} Downloads zur Warteschlange hinzugefügt", "{0} downloads adicionados à fila"],
  "Ajouté à la file d'attente": ["Added to the queue", "Añadido a la cola", "Zur Warteschlange hinzugefügt", "Adicionado à fila"],

  // File d'attente
  "File d'attente": ["Queue", "Cola", "Warteschlange", "Fila"],
  "Aucun téléchargement": ["No downloads", "Ninguna descarga", "Keine Downloads", "Nenhum download"],
  "Tout annuler": ["Cancel all", "Cancelar todo", "Alle abbrechen", "Cancelar tudo"],
  "Annuler tout ce qui est en cours ou en attente": ["Cancel everything running or waiting", "Cancelar todo lo que está en curso o en espera", "Alles Laufende und Wartende abbrechen", "Cancelar tudo que está em andamento ou na fila"],
  "Nettoyer": ["Clear", "Limpiar", "Aufräumen", "Limpar"],
  "Retirer les téléchargements terminés, puis les échecs": ["Remove finished downloads, then failed ones", "Quitar las descargas terminadas y luego las fallidas", "Fertige Downloads entfernen, danach die fehlgeschlagenen", "Remover os downloads concluídos e depois os que falharam"],
  "Réessayer les échecs": ["Retry failed", "Reintentar fallidas", "Fehler wiederholen", "Repetir falhas"],
  "1 téléchargement n'était pas terminé.": ["1 download was not finished.", "1 descarga no había terminado.", "1 Download war nicht fertig.", "1 download não tinha terminado."],
  "{0} téléchargements n'étaient pas terminés.": ["{0} downloads were not finished.", "{0} descargas no habían terminado.", "{0} Downloads waren nicht fertig.", "{0} downloads não tinham terminado."],
  "Reprendre": ["Resume", "Reanudar", "Fortsetzen", "Retomar"],
  "Oublier": ["Discard", "Descartar", "Verwerfen", "Descartar"],
  "Vos téléchargements apparaîtront ici.": ["Your downloads will appear here.", "Tus descargas aparecerán aquí.", "Ihre Downloads erscheinen hier.", "Seus downloads aparecerão aqui."],
  "En attente": ["Waiting", "En espera", "Wartet", "Na fila"],
  "Préparation…": ["Preparing…", "Preparando…", "Vorbereitung…", "Preparando…"],
  "Téléchargement…": ["Downloading…", "Descargando…", "Wird heruntergeladen…", "Baixando…"],
  "Traitement…": ["Processing…", "Procesando…", "Verarbeitung…", "Processando…"],
  "Terminé": ["Done", "Terminado", "Fertig", "Concluído"],
  "Erreur": ["Error", "Error", "Fehler", "Erro"],
  "Annulé": ["Canceled", "Cancelado", "Abgebrochen", "Cancelado"],
  "{0} restantes": ["{0} left", "quedan {0}", "noch {0}", "faltam {0}"],
  "Ouvrir le fichier": ["Open file", "Abrir el archivo", "Datei öffnen", "Abrir o arquivo"],
  "Afficher dans le dossier": ["Show in folder", "Mostrar en la carpeta", "Im Ordner anzeigen", "Mostrar na pasta"],
  "Réessayer": ["Retry", "Reintentar", "Erneut versuchen", "Tentar de novo"],
  "Annuler": ["Cancel", "Cancelar", "Abbrechen", "Cancelar"],
  "Retirer de la liste": ["Remove from list", "Quitar de la lista", "Aus der Liste entfernen", "Remover da lista"],
  "{0} en cours": ["{0} running", "{0} en curso", "{0} laufend", "{0} em andamento"],
  "{0} en attente": ["{0} waiting", "{0} en espera", "{0} wartend", "{0} na fila"],
  "{0} terminé": ["{0} done", "{0} terminada", "{0} fertig", "{0} concluído"],
  "{0} terminés": ["{0} done", "{0} terminadas", "{0} fertig", "{0} concluídos"],
  "{0} en erreur": ["{0} failed", "{0} con error", "{0} fehlgeschlagen", "{0} com erro"],
  "Tous les téléchargements sont terminés ✓": ["All downloads are done ✓", "Todas las descargas han terminado ✓", "Alle Downloads sind fertig ✓", "Todos os downloads foram concluídos ✓"],
  "Terminé : {0}": ["Done: {0}", "Terminado: {0}", "Fertig: {0}", "Concluído: {0}"],
  "Fusion audio + vidéo": ["Merging audio + video", "Uniendo audio + vídeo", "Audio + Video zusammenführen", "Unindo áudio + vídeo"],
  "Conversion audio": ["Converting audio", "Convirtiendo el audio", "Audio umwandeln", "Convertendo o áudio"],
  "Ajout de la miniature": ["Adding thumbnail", "Añadiendo la miniatura", "Vorschaubild hinzufügen", "Adicionando a miniatura"],
  "Ajout des métadonnées": ["Adding metadata", "Añadiendo metadatos", "Metadaten hinzufügen", "Adicionando metadados"],
  "Ajout des sous-titres": ["Adding subtitles", "Añadiendo subtítulos", "Untertitel hinzufügen", "Adicionando legendas"],
  "Suppression des sponsors": ["Removing sponsors", "Quitando patrocinios", "Sponsoren entfernen", "Removendo patrocínios"],
  "Finalisation": ["Finishing", "Finalizando", "Abschluss", "Finalizando"],
  "Traitement": ["Processing", "Procesando", "Verarbeitung", "Processando"],
  "Découpage de l'extrait {0} %": ["Cutting the clip {0}%", "Cortando el fragmento {0} %", "Ausschnitt schneiden {0} %", "Cortando o trecho {0}%"],

  // Premier lancement et mises à jour
  "Bienvenue dans YoutubeDL Studio": ["Welcome to YoutubeDL Studio", "Te damos la bienvenida a YoutubeDL Studio", "Willkommen bei YoutubeDL Studio", "Boas-vindas ao YoutubeDL Studio"],
  "Dernière étape : l'app télécharge les composants dont elle a besoin. Ça ne se fait qu'une fois.": ["Last step: the app downloads the components it needs. This only happens once.", "Último paso: la app descarga los componentes que necesita. Solo se hace una vez.", "Letzter Schritt: Die App lädt die benötigten Komponenten herunter. Das passiert nur einmal.", "Última etapa: o app baixa os componentes de que precisa. Isso só acontece uma vez."],
  "Le moteur de téléchargement": ["The download engine", "El motor de descarga", "Die Download-Engine", "O motor de download"],
  "Fusion audio/vidéo et conversion": ["Audio/video merging and conversion", "Unión de audio/vídeo y conversión", "Audio/Video zusammenführen und umwandeln", "União de áudio/vídeo e conversão"],
  "Requis par YouTube pour déchiffrer les vidéos": ["Needed to decode YouTube videos", "Necesario para descifrar los vídeos de YouTube", "Nötig, um YouTube-Videos zu entschlüsseln", "Necessário para decifrar os vídeos do YouTube"],
  "L'app se ferme puis se rouvre toute seule": ["The app closes, then reopens by itself", "La app se cierra y se vuelve a abrir sola", "Die App schließt sich und öffnet sich von selbst wieder", "O app fecha e reabre sozinho"],
  "Extraction…": ["Extracting…", "Extrayendo…", "Wird entpackt…", "Extraindo…"],
  "Installé ✓": ["Installed ✓", "Instalado ✓", "Installiert ✓", "Instalado ✓"],
  "Échec": ["Failed", "Error", "Fehlgeschlagen", "Falhou"],
  "Plus tard": ["Later", "Más tarde", "Später", "Mais tarde"],
  "Tout est prêt ! Collez un lien pour commencer.": ["All set! Paste a link to get started.", "¡Todo listo! Pega un enlace para empezar.", "Alles bereit! Fügen Sie einen Link ein, um zu beginnen.", "Tudo pronto! Cole um link para começar."],
  "Vérifiez votre connexion internet puis réessayez.": ["Check your internet connection, then try again.", "Comprueba tu conexión a internet y vuelve a intentarlo.", "Prüfen Sie Ihre Internetverbindung und versuchen Sie es erneut.", "Verifique sua conexão com a internet e tente de novo."],
  "{0} : installé, mais ne se lance pas. Un antivirus l'a peut-être bloqué : autorisez YoutubeDL Studio, puis réessayez.": ["{0}: installed, but it does not start. An antivirus may have blocked it: allow YoutubeDL Studio, then try again.", "{0}: instalado, pero no arranca. Puede que un antivirus lo haya bloqueado: autoriza YoutubeDL Studio y vuelve a intentarlo.", "{0}: installiert, startet aber nicht. Vielleicht hat ein Virenschutz es blockiert: Erlauben Sie YoutubeDL Studio und versuchen Sie es erneut.", "{0}: instalado, mas não inicia. Um antivírus pode ter bloqueado: autorize o YoutubeDL Studio e tente de novo."],
  "Attendez la fin des téléchargements pour mettre à jour.": ["Wait for your downloads to finish before updating.", "Espera a que terminen las descargas para actualizar.", "Warten Sie mit dem Aktualisieren, bis die Downloads fertig sind.", "Espere os downloads terminarem para atualizar."],
  "Recherche des mises à jour…": ["Checking for updates…", "Buscando actualizaciones…", "Suche nach Updates…", "Procurando atualizações…"],
  "Mise à jour disponible : {0}": ["Update available: {0}", "Actualización disponible: {0}", "Update verfügbar: {0}", "Atualização disponível: {0}"],
  "Mise à jour": ["Update", "Actualización", "Aktualisierung", "Atualização"],
  "YoutubeDL Studio {0} est disponible. Vos réglages sont conservés.": ["YoutubeDL Studio {0} is available. Your settings are kept.", "YoutubeDL Studio {0} está disponible. Se conservan tus ajustes.", "YoutubeDL Studio {0} ist verfügbar. Ihre Einstellungen bleiben erhalten.", "O YoutubeDL Studio {0} está disponível. Suas configurações são mantidas."],
  "L'app met à jour ses composants.": ["The app is updating its components.", "La app está actualizando sus componentes.", "Die App aktualisiert ihre Komponenten.", "O app está atualizando seus componentes."],
  "Mise à jour incomplète : {0}": ["Update incomplete: {0}", "Actualización incompleta: {0}", "Aktualisierung unvollständig: {0}", "Atualização incompleta: {0}"],
  "Mise à jour terminée.": ["Update complete.", "Actualización terminada.", "Aktualisierung abgeschlossen.", "Atualização concluída."],
  "Tout est déjà à jour.": ["Everything is already up to date.", "Todo está ya actualizado.", "Alles ist bereits aktuell.", "Tudo já está atualizado."],

  // Connexion à YouTube
  "La page de connexion de Google va s'ouvrir. L'app ne voit pas votre mot de passe : elle garde seulement la session, sur ce PC.": ["Google's sign-in page will open. The app does not see your password: it only keeps the session, on this PC.", "Se abrirá la página de inicio de sesión de Google. La app no ve tu contraseña: solo guarda la sesión, en este PC.", "Die Anmeldeseite von Google wird geöffnet. Die App sieht Ihr Passwort nicht: Sie speichert nur die Sitzung, auf diesem PC.", "A página de login do Google vai abrir. O app não vê sua senha: só guarda a sessão, neste PC."],
  "Les téléchargements seront liés à ce compte, et YouTube peut le limiter ou le suspendre s'il y en a beaucoup. Un compte secondaire est conseillé.": ["Downloads will be linked to this account, and YouTube may limit or suspend it if there are many. A secondary account is recommended.", "Las descargas quedarán vinculadas a esta cuenta, y YouTube puede limitarla o suspenderla si son muchas. Se recomienda una cuenta secundaria.", "Downloads werden mit diesem Konto verknüpft, und YouTube kann es bei vielen Downloads einschränken oder sperren. Ein Zweitkonto wird empfohlen.", "Os downloads ficarão ligados a esta conta, e o YouTube pode limitá-la ou suspendê-la se forem muitos. Recomenda-se uma conta secundária."],
  "Continuer": ["Continue", "Continuar", "Weiter", "Continuar"],
  "Connexion annulée.": ["Sign-in canceled.", "Inicio de sesión cancelado.", "Anmeldung abgebrochen.", "Login cancelado."],
  "Connecté à YouTube.": ["Signed in to YouTube.", "Sesión iniciada en YouTube.", "Bei YouTube angemeldet.", "Conectado ao YouTube."],
  "Déconnecté de YouTube.": ["Signed out of YouTube.", "Sesión de YouTube cerrada.", "Von YouTube abgemeldet.", "Desconectado do YouTube."],
  "La déconnexion a échoué.": ["Signing out failed.", "No se pudo cerrar la sesión.", "Die Abmeldung ist fehlgeschlagen.", "Não foi possível sair."],
  "La fenêtre de connexion est déjà ouverte.": ["The sign-in window is already open.", "La ventana de inicio de sesión ya está abierta.", "Das Anmeldefenster ist bereits geöffnet.", "A janela de login já está aberta."],

  // Erreurs expliquées
  "Votre session YouTube n'est plus active. Reconnectez-vous pour continuer.": ["Your YouTube session is no longer active. Sign in again to continue.", "Tu sesión de YouTube ya no está activa. Vuelve a iniciar sesión para continuar.", "Ihre YouTube-Sitzung ist nicht mehr aktiv. Melden Sie sich erneut an, um fortzufahren.", "Sua sessão do YouTube não está mais ativa. Entre de novo para continuar."],
  "YouTube bloque encore votre connexion internet malgré la session choisie. Reconnectez-vous, coupez votre VPN si vous en avez un, ou réessayez plus tard.": ["YouTube still blocks your internet connection despite the chosen session. Sign in again, turn off your VPN if you use one, or try again later.", "YouTube sigue bloqueando tu conexión a pesar de la sesión elegida. Vuelve a iniciar sesión, desactiva tu VPN si usas una o inténtalo más tarde.", "YouTube blockiert Ihre Internetverbindung trotz der gewählten Sitzung weiterhin. Melden Sie sich erneut an, schalten Sie ein eventuelles VPN aus oder versuchen Sie es später.", "O YouTube continua bloqueando sua conexão apesar da sessão escolhida. Entre de novo, desligue a VPN se usar uma ou tente mais tarde."],
  "YouTube demande de se connecter pour vérifier que vous n'êtes pas un robot, et l'app n'a pas trouvé de navigateur connecté à YouTube qui fonctionne. Connectez-vous, puis l'app réessaiera toute seule. Couper un VPN ou attendre quelques heures peut aussi suffire.": ["YouTube asks you to sign in to check that you are not a robot, and the app found no working browser signed in to YouTube. Sign in and the app will retry by itself. Turning off a VPN or waiting a few hours may also be enough.", "YouTube pide iniciar sesión para comprobar que no eres un robot, y la app no encontró ningún navegador con una sesión de YouTube que funcione. Inicia sesión y la app lo reintentará sola. También puede bastar con desactivar la VPN o esperar unas horas.", "YouTube verlangt eine Anmeldung, um zu prüfen, dass Sie kein Roboter sind, und die App hat keinen funktionierenden, bei YouTube angemeldeten Browser gefunden. Melden Sie sich an, dann versucht es die App von selbst erneut. Ein VPN auszuschalten oder ein paar Stunden zu warten kann auch genügen.", "O YouTube pede login para verificar que você não é um robô, e o app não encontrou um navegador conectado ao YouTube que funcione. Entre e o app tentará de novo sozinho. Desligar a VPN ou esperar algumas horas também pode bastar."],
  "Windows empêche de lire la session de ce navigateur. Connectez-vous plutôt directement dans l'app.": ["Windows prevents reading this browser's session. Sign in directly in the app instead.", "Windows impide leer la sesión de este navegador. Mejor inicia sesión directamente en la app.", "Windows verhindert das Lesen der Sitzung dieses Browsers. Melden Sie sich stattdessen direkt in der App an.", "O Windows impede a leitura da sessão deste navegador. Entre diretamente no app."],
  "Cette vidéo a une limite d'âge : YouTube demande un compte connecté.": ["This video is age-restricted: YouTube requires a signed-in account.", "Este vídeo tiene restricción de edad: YouTube exige una cuenta con sesión iniciada.", "Dieses Video hat eine Altersbeschränkung: YouTube verlangt ein angemeldetes Konto.", "Este vídeo tem restrição de idade: o YouTube exige uma conta conectada."],
  "Cette vidéo est privée : il faut un compte qui y a accès.": ["This video is private: you need an account that can access it.", "Este vídeo es privado: hace falta una cuenta con acceso.", "Dieses Video ist privat: Sie brauchen ein Konto mit Zugriff.", "Este vídeo é privado: é preciso uma conta com acesso."],
  "Pas de connexion internet. Vérifiez-la, puis réessayez.": ["No internet connection. Check it, then try again.", "Sin conexión a internet. Compruébala y vuelve a intentarlo.", "Keine Internetverbindung. Prüfen Sie sie und versuchen Sie es erneut.", "Sem conexão com a internet. Verifique e tente de novo."],
  "Le disque est plein. Libérez de la place, puis réessayez.": ["The disk is full. Free up some space, then try again.", "El disco está lleno. Libera espacio y vuelve a intentarlo.", "Der Datenträger ist voll. Geben Sie Speicherplatz frei und versuchen Sie es erneut.", "O disco está cheio. Libere espaço e tente de novo."],
  "Le site a refusé le téléchargement. Cliquez sur « Mettre à jour » en haut, puis réessayez.": ["The site refused the download. Click “Update” at the top, then try again.", "El sitio rechazó la descarga. Haz clic en «Actualizar» arriba y vuelve a intentarlo.", "Die Website hat den Download abgelehnt. Klicken Sie oben auf „Aktualisieren“ und versuchen Sie es erneut.", "O site recusou o download. Clique em “Atualizar” no topo e tente de novo."],

  // Messages du moteur (src/*.rs)
  "Téléchargement impossible ({0}) : {1}": ["Download failed ({0}): {1}", "No se pudo descargar ({0}): {1}", "Download nicht möglich ({0}): {1}", "Não foi possível baixar ({0}): {1}"],
  "Connexion interrompue : {0}": ["Connection lost: {0}", "Conexión interrumpida: {0}", "Verbindung unterbrochen: {0}", "Conexão interrompida: {0}"],
  "Téléchargement incomplet, réessayez.": ["Download incomplete, try again.", "Descarga incompleta, vuelve a intentarlo.", "Download unvollständig, versuchen Sie es erneut.", "Download incompleto, tente de novo."],
  "La vérification de sécurité du fichier téléchargé a échoué. Réessayez ; si cela se répète, ne l'installez pas.": ["The downloaded file failed its security check. Try again; if it keeps happening, do not install it.", "La verificación de seguridad del archivo descargado falló. Inténtalo de nuevo; si continúa, no lo instales.", "Die Sicherheitsprüfung der heruntergeladenen Datei ist fehlgeschlagen. Versuchen Sie es erneut; bei wiederholtem Fehler nicht installieren.", "A verificação de segurança do arquivo baixado falhou. Tente de novo; se persistir, não instale."],
  "Archive invalide : {0}": ["Invalid archive: {0}", "Archivo comprimido no válido: {0}", "Ungültiges Archiv: {0}", "Arquivo compactado inválido: {0}"],
  "Fichiers introuvables dans l'archive : {0}": ["Files missing from the archive: {0}", "Faltan archivos en el comprimido: {0}", "Dateien fehlen im Archiv: {0}", "Arquivos ausentes no pacote: {0}"],
  "Impossible de créer {0} : {1}": ["Could not create {0}: {1}", "No se pudo crear {0}: {1}", "{0} konnte nicht erstellt werden: {1}", "Não foi possível criar {0}: {1}"],
  "Impossible d'écrire dans {0} : {1}": ["Could not write to {0}: {1}", "No se pudo escribir en {0}: {1}", "In {0} kann nicht geschrieben werden: {1}", "Não foi possível gravar em {0}: {1}"],
  "Impossible d'enregistrer {0} : {1}": ["Could not save {0}: {1}", "No se pudo guardar {0}: {1}", "{0} konnte nicht gespeichert werden: {1}", "Não foi possível salvar {0}: {1}"],
  "Impossible de lancer yt-dlp : {0}": ["Could not start yt-dlp: {0}", "No se pudo iniciar yt-dlp: {0}", "yt-dlp konnte nicht gestartet werden: {0}", "Não foi possível iniciar o yt-dlp: {0}"],
  "Réponse illisible : {0}": ["Unreadable response: {0}", "Respuesta ilegible: {0}", "Unlesbare Antwort: {0}", "Resposta ilegível: {0}"],
  "Réponse illisible ({0})": ["Unreadable response ({0})", "Respuesta ilegible ({0})", "Unlesbare Antwort ({0})", "Resposta ilegível ({0})"],
  "La dernière version publiée n'a pas d'installateur.": ["The latest published version has no installer.", "La última versión publicada no tiene instalador.", "Die neueste veröffentlichte Version hat kein Installationsprogramm.", "A última versão publicada não tem instalador."],
  "L'installateur téléchargé est abîmé, réessayez.": ["The downloaded installer is damaged, try again.", "El instalador descargado está dañado, vuelve a intentarlo.", "Das heruntergeladene Installationsprogramm ist beschädigt, versuchen Sie es erneut.", "O instalador baixado está corrompido, tente de novo."],
  "Attendez la fin des téléchargements pour mettre à jour l'app.": ["Wait for your downloads to finish before updating the app.", "Espera a que terminen las descargas para actualizar la app.", "Warten Sie mit dem Aktualisieren der App, bis die Downloads fertig sind.", "Espere os downloads terminarem para atualizar o app."],
  "Sans titre": ["Untitled", "Sin título", "Ohne Titel", "Sem título"],
  "Erreur inconnue": ["Unknown error", "Error desconocido", "Unbekannter Fehler", "Erro desconhecido"],
  "Choisissez un dossier de destination.": ["Choose a destination folder.", "Elige una carpeta de destino.", "Wählen Sie einen Zielordner.", "Escolha uma pasta de destino."],
  "L'affichage s'était arrêté : l'app l'a rouvert.": ["The display had stopped: the app reopened it.", "La pantalla se había detenido: la app la ha vuelto a abrir.", "Die Anzeige war ausgefallen: Die App hat sie wieder geöffnet.", "A tela tinha parado: o app a reabriu."],
  "L'app se ferme.": ["The app is closing.", "La app se está cerrando.", "Die App wird geschlossen.", "O app está fechando."],
  "Échec : {0}": ["Failed: {0}", "Error: {0}", "Fehlgeschlagen: {0}", "Falhou: {0}"],
  "Téléchargements réussis : {0} · en erreur : {1}": ["Downloads completed: {0} · failed: {1}", "Descargas completadas: {0} · con error: {1}", "Downloads fertig: {0} · fehlgeschlagen: {1}", "Downloads concluídos: {0} · com erro: {1}"],
  "Limite de vitesse illisible : écrivez par exemple 5M ou 500K.": ["Invalid speed limit: write for example 5M or 500K.", "Límite de velocidad no válido: escribe, por ejemplo, 5M o 500K.", "Ungültiges Tempolimit: Schreiben Sie zum Beispiel 5M oder 500K.", "Limite de velocidade inválido: escreva, por exemplo, 5M ou 500K."],
  "Échec du téléchargement": ["Download failed", "La descarga falló", "Download fehlgeschlagen", "Falha no download"],
  "Ce direct est en cours : il pourra être téléchargé une fois terminé.": ["This live stream is still running: it can be downloaded once it has ended.", "Este directo sigue en curso: se podrá descargar cuando termine.", "Dieser Livestream läuft noch: Er kann nach dem Ende heruntergeladen werden.", "Esta transmissão ao vivo ainda está em andamento: poderá ser baixada quando terminar."],
  "Les sponsors n'ont pas été coupés : le service SponsorBlock ne répond pas.": ["Sponsors were not removed: the SponsorBlock service is not responding.", "No se han quitado los patrocinios: el servicio SponsorBlock no responde.", "Die Sponsoren wurden nicht entfernt: Der Dienst SponsorBlock antwortet nicht.", "Os patrocínios não foram removidos: o serviço SponsorBlock não responde."],
  "{0} vidéos sur {1} téléchargées.": ["{0} of {1} videos downloaded.", "{0} de {1} vídeos descargados.", "{0} von {1} Videos heruntergeladen.", "{0} de {1} vídeos baixados."],
  "{0} vidéos sur {1} téléchargées. Dernière erreur : {2}": ["{0} of {1} videos downloaded. Last error: {2}", "{0} de {1} vídeos descargados. Último error: {2}", "{0} von {1} Videos heruntergeladen. Letzter Fehler: {2}", "{0} de {1} vídeos baixados. Último erro: {2}"],
  "Cette vidéo est réservée aux membres de la chaîne : il faut un compte abonné.": ["This video is for channel members only: you need a member account.", "Este vídeo es solo para miembros del canal: hace falta una cuenta miembro.", "Dieses Video ist nur für Kanalmitglieder: Sie brauchen ein Mitgliedskonto.", "Este vídeo é só para membros do canal: é preciso uma conta de membro."],
  "YouTube limite votre connexion après beaucoup de téléchargements. Attendez environ une heure, puis réessayez.": ["YouTube is limiting your connection after many downloads. Wait about an hour, then try again.", "YouTube limita tu conexión tras muchas descargas. Espera alrededor de una hora y vuelve a intentarlo.", "YouTube begrenzt Ihre Verbindung nach vielen Downloads. Warten Sie etwa eine Stunde und versuchen Sie es dann erneut.", "O YouTube está limitando sua conexão depois de muitos downloads. Espere cerca de uma hora e tente de novo."],
  "{0}. La vidéo est restée dans {1}": ["{0}. The video was left in {1}", "{0}. El vídeo se quedó en {1}", "{0}. Das Video liegt noch in {1}", "{0}. O vídeo ficou em {1}"],
  "Introuvable, déplacé ou supprimé : {0}": ["Not found, moved or deleted: {0}", "No encontrado, movido o eliminado: {0}", "Nicht gefunden, verschoben oder gelöscht: {0}", "Não encontrado, movido ou excluído: {0}"],
  "yt-dlp n'a produit aucun fichier.": ["yt-dlp did not produce any file.", "yt-dlp no generó ningún archivo.", "yt-dlp hat keine Datei erzeugt.", "O yt-dlp não gerou nenhum arquivo."],
  "Temps invalide : « {0} ». Écrivez par exemple 1:30.": ["Invalid time: “{0}”. Write for example 1:30.", "Tiempo no válido: «{0}». Escribe, por ejemplo, 1:30.", "Ungültige Zeit: „{0}“. Schreiben Sie zum Beispiel 1:30.", "Tempo inválido: “{0}”. Escreva, por exemplo, 1:30."],
  "La fin de l'extrait doit être après le début.": ["The end of the clip must be after its start.", "El final del fragmento debe ir después del inicio.", "Das Ende des Ausschnitts muss nach dem Anfang liegen.", "O fim do trecho deve vir depois do início."],
  "Fichier téléchargé illisible.": ["The downloaded file is unreadable.", "El archivo descargado no se puede leer.", "Die heruntergeladene Datei ist nicht lesbar.", "O arquivo baixado está ilegível."],
  "Découpage impossible : {0}": ["Could not cut the clip: {0}", "No se pudo cortar: {0}", "Schneiden nicht möglich: {0}", "Não foi possível cortar: {0}"],
  "L'extrait commence après la fin de la vidéo, qui dure {0}.": ["The clip starts after the end of the video, which is {0} long.", "El fragmento empieza después del final del vídeo, que dura {0}.", "Der Ausschnitt beginnt nach dem Ende des Videos, das {0} dauert.", "O trecho começa depois do fim do vídeo, que dura {0}."],
};

let lang = "fr";

/** Langue de Windows si l'app la connaît, sinon l'anglais. */
function systemLang() {
  for (const l of navigator.languages || []) {
    const code = l.slice(0, 2).toLowerCase();
    if (LANGS.includes(code)) return code;
  }
  return "en";
}

/** Traduit un texte écrit en français dans le code. */
function L(key, ...args) {
  const text = lang === "fr" ? key : TR[key]?.[LANGS.indexOf(lang) - 1] ?? key;
  return text.replace(/\{(\d)\}/g, (_, i) => args[i] ?? "");
}

const PATTERNS = Object.keys(TR).filter((k) => /\{\d\}/.test(k)).map((k) => [k, new RegExp("^" +
  k.split(/\{\d\}/).map((s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("(.+?)") + "$")]);

/** Traduit un message venu du moteur, qui contient déjà ses valeurs. */
function Lmsg(msg) {
  const text = String(msg ?? "");
  if (lang === "fr" || !text) return text;
  return text.split("\n").map((line) => {
    if (TR[line]) return L(line);
    for (const [key, re] of PATTERNS) {
      const m = line.match(re);
      if (m) return L(key, ...m.slice(1).map(Lmsg));
    }
    return line;
  }).join("\n");
}

/** Textes écrits dans index.html, relevés une fois au lancement. */
const STATIC = [];
function collectStatic() {
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n; (n = walk.nextNode());) {
    const node = n, key = n.data.trim();
    const [before, after] = n.data.split(key || "\0");
    if (TR[key]) STATIC.push(() => { node.data = before + L(key) + after; });
  }
  for (const attr of ["title", "placeholder"]) {
    for (const el of document.querySelectorAll(`[${attr}]`)) {
      const key = el.getAttribute(attr);
      if (TR[key]) STATIC.push(() => el.setAttribute(attr, L(key)));
    }
  }
}
function translateStatic() {
  document.documentElement.lang = lang;
  STATIC.forEach((apply) => apply());
}

if (typeof module !== "undefined") module.exports = { TR, LANGS, L, Lmsg, setLang: (l) => { lang = l; } };
