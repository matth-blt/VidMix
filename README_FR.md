![VidMix Banner](https://github.com/user-attachments/assets/20b08280-e972-41db-af05-7f7e5fdec0eb)

# 🎬 VidMix

[![English](https://img.shields.io/badge/lang-English-blue.svg)](README.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?logo=tauri)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust)](https://www.rust-lang.org/)

Une application de bureau légère pour l'encodage vidéo, le téléchargement YouTube et l'extraction d'images, construite avec Tauri 2 et un backend en Rust, dont l'interface existe en français et en anglais et suit automatiquement la langue du système sous Windows, macOS et Linux.

## 📋 Fonctionnalités

- ✅ **Encodage Vidéo** - H.264, H.265, AV1, VP9, ProRes et FFV1, avec des codecs filtrés selon le conteneur choisi (MP4, MKV, MOV, WebM)
- ✅ **Préréglages de Qualité** - Légère, équilibrée ou haute, complétés par la résolution, la fréquence d'images et le traitement de l'audio
- ✅ **Téléchargement YouTube** - Vidéo et audio, audio seul (MP3) ou vidéo seule, plafonné à 2160p, 1080p ou 720p, ou n'importe quel identifiant de format yt-dlp
- ✅ **Extraction d'Images** - L'image à la position de l'aperçu ou toutes les images, en PNG, TIFF ou JPEG
- ✅ **Lecteur d'Aperçu** - Lecture native, avec un aperçu image par image généré par FFmpeg pour les formats que le moteur web ne sait pas lire
- ✅ **Infos Média** - Métadonnées détaillées via FFprobe, que l'on peut copier dans le presse-papiers
- ✅ **File de Traitement** - Les tâches s'exécutent dans l'ordre, peuvent être annulées, indiquent leur vitesse et le temps restant, et alimentent un journal
- ✅ **Assistant Premier Lancement** - Détection de FFmpeg, FFprobe et yt-dlp, puis téléchargement en un clic de ceux qui manquent
- ✅ **Multi-Plateforme** - macOS, Windows et Linux

## 🚀 Installation

### Pour les Utilisateurs (Installeurs)
Téléchargez la dernière version depuis la page [Releases](https://github.com/matth-blt/VidMix-app-electron/releases) :
- **macOS** : `.dmg`
- **Windows** : `.exe` (NSIS, installation par utilisateur) ou `.msi`
- **Linux** : `.deb`, `.rpm` ou `AppImage`

Sous Linux, la lecture native dans l'aperçu passe par GStreamer, si bien qu'il faut installer `gstreamer1.0-plugins-good` et `gstreamer1.0-libav` (le `.deb` les recommande) ; sans eux, VidMix se rabat sur un aperçu image par image.

### Pour les Développeurs

#### Prérequis
- **Node.js 18+** et **npm**
- **Rust** (toolchain stable, via [rustup](https://rustup.rs/))
- Les [dépendances système de Tauri](https://v2.tauri.app/start/prerequisites/) pour votre plateforme, par exemple sous Debian ou Ubuntu :
  ```bash
  sudo apt install libwebkit2gtk-4.1-dev build-essential libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```

#### Installation
```bash
git clone https://github.com/matth-blt/VidMix-app-electron.git
cd VidMix-app-electron
npm install
npm run dev
```

## 📦 Structure du Projet

```
VidMix-app-electron/
├── src/                     # Interface (HTML/CSS/modules ES, sans bundler)
│   ├── index.html           # Fenêtre principale
│   ├── setup.html           # Assistant de premier lancement
│   ├── css/                 # app.css, setup.css
│   └── js/
│       ├── app.js           # Point d'entrée : navigation, fenêtre, glisser-déposer
│       ├── api.js           # Enveloppe des API Tauri
│       ├── i18n.js          # Textes en français et en anglais
│       ├── source.js        # Vidéo source, lecteur d'aperçu, navigation
│       ├── encode.js        # Réglages d'export
│       ├── frames.js        # Extraction d'images
│       ├── info.js          # Infos média
│       ├── download.js      # Téléchargements yt-dlp
│       ├── queue.js         # File de traitement et journal
│       ├── settings.js      # Dialogue des outils
│       └── setup.js         # Assistant de premier lancement
├── src-tauri/               # Backend Rust
│   ├── src/
│   │   ├── lib.rs           # Fenêtres, commandes, démarrage
│   │   ├── binaries.rs      # Détection de FFmpeg, FFprobe et yt-dlp
│   │   ├── i18n.rs          # Détection de la langue du système
│   │   ├── process.rs       # Processus enfants en flux continu, annulation
│   │   ├── tasks.rs         # Tâches d'encodage, d'extraction et de téléchargement
│   │   ├── media.rs         # Infos FFprobe et images d'aperçu
│   │   ├── media_server.rs  # Serveur HTTP local du lecteur d'aperçu
│   │   └── installer.rs     # Téléchargement et extraction des binaires
│   ├── capabilities/        # Permissions des fenêtres
│   ├── icons/               # sources : icon.svg (macOS) et icon-square.svg (autres tailles)
│   └── tauri.conf.json
└── package.json             # Scripts de la CLI Tauri
```

## 🛠️ Scripts Disponibles

| Commande | Description |
|----------|-------------|
| `npm run dev` | Démarrer en mode développement |
| `npm run build` | Construire les installeurs de la plateforme courante |
| `npm test` | Lancer les tests Rust |
| `npm run tauri -- <args>` | Toute autre commande de la CLI Tauri |

## 🔧 Binaires Requis

VidMix pilote les outils suivants :
- **FFmpeg** - Encodage vidéo et extraction d'images
- **FFprobe** - Analyse des médias
- **yt-dlp** - Téléchargement

Une installation système (Homebrew, apt, winget…) est utilisée dès qu'elle se trouve dans le `PATH`, et les préfixes Homebrew et MacPorts sont aussi explorés sous macOS ; à défaut, l'assistant ou le dialogue Réglages télécharge les binaires dans le dossier de données de l'application, tandis que ceux déjà téléchargés par la version Electron de VidMix sont réutilisés.

Une vidéo peut aussi être ouverte en la déposant sur la fenêtre ou en passant son chemin en ligne de commande (`vidmix video.mp4`).

## 🤝 Contribution

1. Fork le dépôt
2. Créer une branche feature (`git checkout -b feature/super-feature`)
3. Commit les changements (`git commit -m 'Ajouter feature'`)
4. Push sur la branche (`git push origin feature/super-feature`)
5. Ouvrir une Pull Request

## 📄 Licence

Licence MIT - voir [LICENSE](LICENSE) pour les détails.

## 🙏 Remerciements

- [FFmpeg](https://ffmpeg.org/) - Traitement vidéo
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) - Téléchargement
- [Tauri](https://tauri.app/) - Framework desktop
- [Enhancr](https://github.com/mafiosnik777/enhancr) - Inspiration UI/UX d'origine
