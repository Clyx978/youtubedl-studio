# Historique des versions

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
