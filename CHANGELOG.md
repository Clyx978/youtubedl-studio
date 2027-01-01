# Historique des versions

## 1.10.0 — 1er janvier 2027

Nouvelle mise en page, mêmes fonctions.

- Deux volets bord à bord, séparés par leur teinte : les réglages à gauche, la file à droite, plus étroite.
- « Télécharger » et la taille estimée restent toujours visibles, en bas des réglages.
- « Analyser » devient un bouton discret dans la barre du lien : le rouge est réservé à « Télécharger », aux réglages choisis et à la progression.
- Réglages alignés sur un même axe : libellé à gauche, choix à droite. Options avancées rangées en trois groupes : Contenu, Fichiers, Réseau.
- En haut, les composants et « Mettre à jour » sont réunis, puis viennent la langue et le compte.
- Chiffres de même largeur : résolutions, tailles et durées ne bougent plus quand elles changent.
- File : une ligne par téléchargement, sans cadre ; la barre disparaît une fois le téléchargement fini.
- Composant manquant : l'alerte reste visible même dans une petite fenêtre.

## 1.9.0 — 31 décembre 2026

Même disposition, apparence plus sobre. Aucune fonction retirée.

- Fini le dégradé rose et violet, les halos et les taches de couleur : des gris unis et un seul rouge, plus calme, pour l'action principale, les réglages choisis et la progression.
- L'icône garde son dessin, dans ce même rouge.
- Étiquettes en minuscules et textes gris plus lisibles.
- Les messages s'affichent en bas à droite : ils ne cachent plus « Télécharger ».
- L'app respecte le réglage de Windows qui supprime les animations.
- Corrigé : étiquettes collées aux boutons du dessus, miniatures étirées dans la file.

## 1.8.7 — 27 décembre 2026

- Lien d'une vidéo qui fait partie d'une playlist : une case « Seulement cette vidéo » apparaît sous le lien. Cochée, l'app ne prend que cette vidéo, et s'en souvient pour les prochains liens.

## 1.8.6 — 27 décembre 2026

- L'analyse et les téléchargements ne restent plus bloqués quand l'IPv6 de la connexion est en panne : l'app s'en rend compte et passe par l'IPv4, comme le fait un navigateur.
- Retiré : le contournement du service WMI ajouté en 1.8.5. Ce n'était pas la cause.

## 1.8.5 — 27 décembre 2026

- L'analyse d'un lien pouvait tourner sans fin : au démarrage, yt-dlp attend un service de Windows (WMI) qui peut ne pas répondre. Il s'en passe maintenant.
- L'analyse ne peut plus rester bloquée sans rien dire : si yt-dlp se fige ou si le site ne répond plus, l'app l'arrête et explique quoi faire.

## 1.8.4 — 26 décembre 2026

Sécurité : nouvelle vérification complète, mise à jour conseillée.

- Un site malveillant ne peut plus pousser FFmpeg à contacter un serveur de son choix par une fausse vidéo (fuite possible d'une empreinte de votre session Windows).
- Analyser une playlist n'interroge plus que des vidéos du même site, jamais une adresse de votre réseau local.
- Votre session YouTube n'est plus envoyée qu'à YouTube et Google, à aucun autre site.
- yt-dlp, FFmpeg et Deno téléchargés sont vérifiés par une somme de contrôle.

## 1.8.3 — 26 décembre 2026

Sécurité : mise à jour conseillée à tous.

- Un site malveillant ne peut plus faire déplacer par l'app un fichier qui n'est pas un téléchargement.
- yt-dlp n'exécute plus de module ou de programme déposé par quelqu'un d'autre à la racine d'un disque ou dans un dossier partagé. Les greffons yt-dlp installés à la main ne sont donc plus utilisés par l'app.
- « Ouvrir » ne lance que des vidéos, des sons, des images et des dossiers. Tout autre fichier est seulement montré dans son dossier.
- La fenêtre de l'app ne peut plus afficher autre chose que son interface.
- Les outils et les mises à jour téléchargés ont une taille maximale.

## 1.8.2 — 24 décembre 2026

Ouverture sans page blanche, app plus réactive.

- La fenêtre est sombre dès l'ouverture : plus de page blanche. Pareil quand on l'agrandit, et pour la fenêtre de connexion.
- Les versions de yt-dlp et de FFmpeg sont vérifiées environ une demi-seconde plus tôt. En attendant, celles de la dernière fois s'affichent en gris.
- Grosse file d'attente ou longue playlist : les clics répondent 2 à 4 fois plus vite, et l'app occupe beaucoup moins le processeur.
- Si l'affichage s'arrête tout seul (souvent à cause d'un logiciel comme RivaTuner), l'app le rouvre au lieu de rester vide. Les téléchargements en cours finissent d'abord.
- Un arrêt de l'affichage au mauvais moment ne bloque plus l'app.
- Les réglages et la file sont enregistrés plus vite : un arrêt brutal ne les perd presque plus.

## 1.8.1 — 24 décembre 2026

Corrections après une chasse aux bugs, chacun reproduit puis vérifié.

- Un double-clic sur « Réessayer les échecs », « Nettoyer » ou la corbeille n'annule et n'efface plus d'autres téléchargements.
- Avec « Couper les sponsors », « Réessayer » reprend aussi au même endroit, et la progression ne saute plus à 100 % au départ.
- Une vidéo qui vient d'être téléchargée est décochée, aussi dans une recherche : elle n'est plus prise deux fois.
- Annuler une playlist prise d'un bloc, ou fermer l'app, garde les vidéos déjà finies. « Réessayer » ne prend que les autres.
- Clé USB retirée ou yt-dlp bloqué : ce qui était déjà téléchargé n'est plus perdu si vous réessayez trop tôt.
- Un emoji abîmé dans un titre ne rend plus toute la playlist illisible.
- Vidéo remplacée par le site entre deux essais : l'app recommence, au lieu de mélanger les deux versions.
- Un titre ou un dossier comme « Members Only » ne donne plus un faux message d'erreur.
- « Reprendre » ne propose plus ce que vous avez téléchargé entre-temps.
- Aussi : coupure entre l'image et le son signalée, FFmpeg abîmé détecté, titres remplis d'emojis acceptés, lien déjà utilisé plus proposé.

## 1.8.0 — 23 décembre 2026

Relecture complète, nouvelles fonctions et app plus légère.

Nouveau :

- Recherche YouTube par mots, directement dans le champ du lien.
- « Seulement cette vidéo » pour un lien qui contient aussi une playlist. Un lien copié pendant la lecture automatique (« Mix ») ne coche plus des centaines de vidéos.
- Ce qui n'était pas terminé est proposé au lancement suivant : « Reprendre » ou « Oublier ».
- « Réessayer les échecs » relance tous les échecs d'un coup.
- Les vidéos déjà téléchargées sont marquées et décochées dans les playlists.
- Avancement dans la barre des tâches, qui clignote quand la file est finie.

Corrections :

- Un lien expiré ou refusé en route ne fait plus tout perdre : l'app en demande un nouveau et reprend au même endroit. « Réessayer » reprend aussi ce qui était déjà téléchargé.
- L'app prévient quand les sous-titres demandés manquent, et quand le site ne répond plus.
- Premier lancement sans internet : « Réessayer » reste visible dans une petite fenêtre.
- La progression de la file ne recule plus, et le temps restant reste juste après avoir réduit la fenêtre.
- Les vidéos privées ou supprimées d'une playlist ne sont plus cochées.
- Une session YouTube qui ne marche pas n'est plus réessayée pour chaque vidéo.
- Messages clairs et traduits pour les erreurs courantes, contrastes, clavier et lecteurs d'écran améliorés.

Plus rapide :

- L'interface occupe beaucoup moins le processeur et la carte graphique pendant un téléchargement.
- Grandes chaînes : les 500 premières vidéos s'affichent vite, puis « Tout charger ».
- Premier lancement plus court : les composants s'installent en même temps.

## 1.7.4 — 22 décembre 2026

- Le PC ne se met plus en veille tout seul pendant les téléchargements. L'écran peut s'éteindre, et la veille normale revient dès que la file est finie.

## 1.7.3 — 22 décembre 2026

Corrections après une nouvelle vérification complète par trois relecteurs externes.

- Une courte coupure d'internet ne fait plus perdre les téléchargements en cours : l'app attend et reprend, pendant environ deux minutes.
- Longues playlists : cocher une vidéo ne fait plus sauter la liste vers d'autres vidéos.
- Un direct en cours est signalé clairement, au lieu de bloquer la file sur « Préparation… ».
- Fermer l'app pendant une connexion à YouTube ne fait plus perdre la session précédente.
- L'installation et les mises à jour marchent aussi derrière un proxy SOCKS.
- Limite de vitesse respectée aussi pour les vidéos en plusieurs morceaux.
- Dossier de destination très long : le titre est raccourci pour que Windows accepte le fichier.
- Playlist dans son propre dossier : la destination « C:\ » marche de nouveau.
- L'app prévient quand les sponsors n'ont pas pu être coupés. Un FLAC sans sponsors affiche la bonne durée, et un extrait MKV garde sa miniature.
- Affichage : plus de « 0 % » figé quand la taille est inconnue, détails complets dans une petite fenêtre, options accessibles au clavier, point rouge et messages de mise à jour corrigés.

## 1.7.2 — 22 décembre 2026

Corrections après une relecture complète, dont trois externes sur les parties critiques.

- « Réessayer » après un échec d'enregistrement ne peut plus effacer la vidéo terminée que l'app avait gardée.
- « Annuler » juste après le début d'un téléchargement l'arrête à tous les coups.
- Grandes files et playlists (500 vidéos et plus) : la fenêtre reste fluide.
- Le menu du clic droit ne propose plus « Actualiser » sur un message, ce qui vidait la file.
- Vidéos de téléphone très hautes (1080×2400) : « 1080p » ne descend plus à 720p.
- Un titre coupé au milieu d'un emoji ne fait plus perdre la vidéo.
- Un dossier où Windows interdit d'écrire est signalé avant de télécharger, et non après.
- Mises à jour : le proxy de Windows est utilisé, un yt-dlp bloqué par l'antivirus ne remplace plus celui qui marche, et le point rouge ne disparaît plus quand la recherche échoue.
- Un dossier réseau absent ne fige plus la fenêtre au lancement.
- Extraits de fichiers .ts, .mpg ou .ogv corrigés. Audio « Original » d'une vidéo muette : erreur au lieu de « Terminé ».
- Taille estimée et temps restant plus justes dans quelques cas rares ; fermer l'app efface toujours les fichiers temporaires de connexion.

## 1.7.1 — 21 décembre 2026

Corrections après une relecture complète par un relecteur externe.

- Films et vidéos très larges : « 1080p » prenait la version 1440p, plus lourde et parfois illisible sur une télé. La qualité choisie est maintenant respectée, et la taille estimée aussi.
- « Mettre à jour » : si le yt-dlp installé sur le PC ne peut pas être mis à jour, l'app installe sa propre copie. Avant, le point rouge restait et l'app disait « Tout est déjà à jour ».
- Une playlist ajoutée comme un seul téléchargement indique combien de vidéos ont réussi, et la dernière erreur.
- Limite de vitesse : un nombre sans unité (« 5 ») est refusé avec une explication, au lieu de limiter à 5 octets par seconde.
- Le temps restant de la file n'est plus faussé quand le PC sort de veille.
- Messages clairs pour une vidéo réservée aux membres et quand YouTube limite la connexion.
- Les voyants du haut se remettent à jour après « Réessayer » sur l'écran d'installation.

## 1.7.0 — 21 décembre 2026

- Temps restant de toute la file, à côté de la progression globale. C'est un compte à rebours calculé sur la vitesse réelle des dernières minutes : il apparaît après 20 à 60 secondes et suit la file quand vous ajoutez ou annulez des vidéos.

## 1.6.0 — 21 décembre 2026

- Au lancement, l'app cherche s'il y a une mise à jour (l'app, yt-dlp, FFmpeg ou Deno). S'il y en a une, un point rouge apparaît sur « Mettre à jour » ; passez la souris dessus pour voir laquelle. Rien n'est installé sans votre clic.

## 1.5.2 — 21 décembre 2026

Corrections après une quatrième relecture complète du code.

- Limite de vitesse : « 5 Mo/s », « 5MB » ou « 2,5M » sont acceptés, au lieu de faire échouer tous les téléchargements.
- Une vidéo privée est annoncée comme privée dans la file, et non comme un blocage « robot ».
- Le message de fin indique aussi les téléchargements en erreur.
- Page avec plusieurs vidéos : seules celles qui sont cochées sont téléchargées.
- Un lien qui donne deux vidéos du même titre n'en perd plus une.
- Modifier le lien vide l'ancienne analyse, et « Coller » prévient si le texte n'est pas un lien.
- Fermer l'app pendant la préparation d'un téléchargement demande confirmation.
- Si yt-dlp plante au début d'un téléchargement, l'app réessaie une fois.
- Petits défauts : noms de fichiers en « NA - », extrait sans heure de fin quand la durée est inconnue, dossier temporaire oublié sur une clé USB débranchée, reconnexion à YouTube.

## 1.5.1 — 21 décembre 2026

Corrections après une troisième relecture complète du code.

- Effacer le lien vide aussi l'analyse, au lieu de garder l'ancienne vidéo prête à télécharger.
- Une vidéo dont des morceaux manquaient était annoncée comme terminée : l'app affiche maintenant une erreur.
- Dans les autres langues que le français, certains titres de vidéos étaient traduits à l'écran.
- « Mettre à jour » échouait si une analyse était en cours.
- Extrait impossible pour les vidéos dont la largeur ou la hauteur est impaire.
- Titres très longs (TikTok, Facebook…) : le téléchargement échouait.
- Quand un lien donne plusieurs fichiers, un seul raté faisait perdre les suivants.
- Fermer la fenêtre de connexion sans se connecter garde la session d'avant.
- Se déconnecter de YouTube pouvait afficher une erreur alors que c'était fait.
- Ouvrir un fichier déplacé ou supprimé l'explique, au lieu d'ouvrir le dossier Documents.
- Si yt-dlp plante pendant l'analyse, l'app réessaie une fois et affiche la vraie raison.
- Petits défauts : vidéos 8K annoncées en 4K, miniatures vides sur la page « Playlists » d'une chaîne, playlists au nom réservé par Windows, message de fin de mise à jour.

## 1.5.0 — 21 décembre 2026

- L'app parle français, anglais, espagnol, allemand et portugais. Elle prend la langue de Windows, et un menu en haut permet d'en changer.
- L'installateur suit aussi la langue de Windows.
- README traduit dans les mêmes langues.

## 1.4.0 — 21 décembre 2026

- Taille totale estimée dès l'analyse, pour une vidéo comme pour une playlist. Elle suit la qualité, le format, l'extrait et les vidéos cochées.
- Pour une playlist, l'estimation s'affiche tout de suite, puis se précise en analysant cinq vidéos.
- Le bouton « Mettre à jour » met aussi à jour l'app elle-même depuis GitHub, ainsi que FFmpeg et Deno. L'app se ferme, s'installe et se rouvre toute seule.
- Le numéro de version est écrit en haut de l'app.

## 1.3.1 — 20 décembre 2026

Corrections après une deuxième relecture du code.

- Un yt-dlp, Node ou Deno trop ancien déjà présent sur le PC empêchait l'app de marcher, ou limitait la qualité : elle installe maintenant les siens.
- Annuler un téléchargement laissait 30 Mo de fichiers temporaires à chaque fois.
- Extrait MKV ou WEBM avec sous-titres : quelques secondes vides au début.
- MKV choisi pouvait donner un MP4 quand la vidéo n'existe qu'en un seul fichier.
- Coller un nouveau lien l'écrivait à la suite de l'ancien.
- F5 ou « Actualiser » vidait la file alors que les téléchargements continuaient.
- Les Shorts étaient annoncés en « 1920p » : c'est du 1080p.
- Fusion ou conversion ratée (disque plein…) : la vraie erreur s'affiche.
- Composant bloqué par un antivirus : l'app l'explique, au lieu de le retélécharger sans fin. L'installation des composants accepte aussi les antivirus qui inspectent les connexions.
- Sessions Opera et Firefox (Microsoft Store) reconnues.
- Un clic sur « Annuler » pouvait être ignoré, et un double-clic sur « Télécharger » lançait deux fois la même vidéo.

## 1.3.0 — 20 décembre 2026

Corrections après une relecture complète du code.

- Les titres avec accents ou emojis pouvaient faire échouer le téléchargement sur un PC neuf.
- Un fichier déjà présent n'est plus jamais écrasé, supprimé ou confondu avec un autre du même titre : le nouveau s'appelle `Titre (2)`.
- Annuler, fermer l'app ou un plantage ne laisse plus de fichiers temporaires. Fermer pendant un téléchargement demande une confirmation.
- Une seule app à la fois : la relancer remet la fenêtre ouverte au premier plan.
- Sous-titres bien calés dans les extraits MP4, sans fichiers `.vtt` à côté. Un sous-titre refusé par YouTube n'annule plus la vidéo.
- Les options « Date d'origine » et « Chapitres » (désactivée) font enfin ce qu'elles disent.
- WEBM choisi pour une vidéo qui n'existe pas en WEBM : donne un MKV au lieu d'une erreur.
- Les étapes (fusion, conversion…) s'affichent dans la file, et le bouton rappelle l'extrait choisi.
- Installation des composants : une connexion coupée affiche une erreur au lieu de bloquer.

## 1.2.1 — 20 décembre 2026

- **Qualité** : « Meilleure » avec « Compatibilité maximale » pouvait prendre du 360p alors que le 1080p existait. La résolution passe maintenant toujours avant le format.
- La résolution réellement obtenue s'affiche dans la file (ex. 1080p60).
- Champs qui devenaient blancs dans les options avancées.

## 1.2.0 — 20 décembre 2026

- **Extrait** : coupe exacte (avant : image bloquée ou noire au début et plusieurs secondes en trop).
- **Extrait** : enregistré dans son propre fichier (`Titre [0m30-2m15].mp4`), sans jamais écraser la vidéo complète. Les temps impossibles sont refusés avant de télécharger. L'annulation marche aussi pendant la coupe.
- **Session YouTube automatique** : l'app essaie les navigateurs connectés (Zen, Chrome, Edge, Brave, Firefox…), puis le compte de l'app, et ne demande de se connecter qu'en dernier recours.
- **Connexion qui se perdait** : l'app renouvelle maintenant la session toute seule.

## 1.1.0 — 18 décembre 2026

- Connexion à YouTube dans l'app, contre l'erreur « Sign in to confirm you're not a bot ».
- Setup qui met à jour l'app déjà installée en un double-clic.

## 1.0.0 — 18 décembre 2026

- Première version (code et Setup non conservés).
