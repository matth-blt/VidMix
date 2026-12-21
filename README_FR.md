<p align="center">
  <img src="src-tauri/icons/icon.png" width="112" alt="Icône de VidMix">
</p>

<h1 align="center">VidMix</h1>

<p align="center">
  Encoder des vidéos, les télécharger et en extraire les images, dans une application de bureau légère construite avec Tauri et Rust.
</p>

<p align="center">
  <a href="https://github.com/matth-blt/VidMix-app-electron/releases">Télécharger</a> ·
  <a href="README.md">English</a>
</p>

![Interface de VidMix](docs/screenshot-fr.png)

## Fonctionnalités

- Encodage en H.264, H.265, AV1, VP9, ProRes ou FFV1, dans un conteneur MP4, MKV, MOV ou WebM, avec des préréglages de qualité ainsi que le choix de la résolution et de la fréquence d'images.
- Téléchargement de vidéos ou de pistes audio avec yt-dlp, à la meilleure qualité disponible ou à celle que l'on choisit.
- Extraction de l'image affichée dans l'aperçu ou de toutes les images de la vidéo, en PNG, TIFF ou JPEG.
- Aperçu de la vidéo source, accompagné de ses caractéristiques détaillées (codecs, résolution, débit…).
- File de traitement qui affiche la progression et le temps restant, permet d'annuler une tâche et conserve un journal.
- Interface en français ou en anglais, selon la langue du système.
- macOS, Windows et Linux.

## Installation

Téléchargez l'installeur correspondant à votre système sur la page [Releases](https://github.com/matth-blt/VidMix-app-electron/releases).

VidMix s'appuie sur FFmpeg et yt-dlp : il utilise les versions déjà installées sur le système et propose, au premier lancement, de télécharger celles qui manquent.

Sous Linux, la lecture native dans l'aperçu nécessite les plugins GStreamer (`gstreamer1.0-plugins-good` et `gstreamer1.0-libav`), faute de quoi l'aperçu affiche des images fixes.

## Développement

Il faut Node.js 18 ou plus, Rust (version stable) ainsi que les [prérequis de Tauri](https://v2.tauri.app/start/prerequisites/) propres à votre système.

```bash
npm install
npm run dev     # lancer l'application en mode développement
npm run build   # construire les installeurs
npm test        # lancer les tests Rust
```

L'interface se trouve dans `src/` (HTML, CSS et modules JavaScript, sans bundler), tandis que le backend se trouve dans `src-tauri/` (Rust : tâches FFmpeg et yt-dlp, téléchargement des outils, serveur d'aperçu).

## Licence

MIT, voir [LICENSE](LICENSE).

Construit avec [FFmpeg](https://ffmpeg.org/), [yt-dlp](https://github.com/yt-dlp/yt-dlp) et [Tauri](https://tauri.app/), sur un design d'origine inspiré d'[Enhancr](https://github.com/mafiosnik777/enhancr).
