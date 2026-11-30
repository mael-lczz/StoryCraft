# StoryCraft

**Des storyboards vectoriels sur A4, hors ligne et sans compte.**

StoryCraft est une application native écrite en Rust (egui). Elle vise d'abord macOS ; le code est prévu pour compiler aussi sous Windows et Linux. L'interface est en français.

*[Read in English](README.md)*

Version 0.1.0. Projet indépendant, dans les conventions de la suite ArtCraft, non affilié à ArtCraft.

---

## Ce que fait l'app

### Mise en page
- Page A4, portrait ou paysage, 1, 2, 4, 6 ou 9 cases par page.
- Ratio d'image : 16:9, 9:16, 4:3, 1:1, 4:5, 2.39:1 ou personnalisé.
- Titre du projet et pagination sur chaque page. Un triangle orange signale un texte qui ne tient pas en entier.
- Modèles de mise en page enregistrables.

### Plans et champs
- Numéro automatique (modifiable), durée par plan et durée totale.
- Champs sous l'image : action, texte, voix off, musique, SFX, transition.
- Champs techniques : valeur, hauteur, mouvement, focale, raccord, avec suggestions et saisie libre.
- Champs à afficher, masquer, renommer, réordonner, ajouter ou supprimer, en texte libre ou en liste.

### Dessin et presets
- Plume, ligne, rectangle, ellipse, polygone, texte, sélection et sélection directe.
- Import d'image avec recadrage dans la case.
- 113 presets à glisser dans les cases : personnages, flèches, cadres et décor. Ils restent modifiables, et une sélection peut devenir un preset personnel.

### Fichiers
- Projets `.storycraft`, sauvegarde automatique, récupération, projets récents.
- Export PDF vectoriel, fidèle à l'aperçu.

## Compiler et lancer

Le dépôt ne contient que le code source. Il faut Rust 1.95 ou plus récent ([rustup.rs](https://rustup.rs)) et, sur macOS, les outils Xcode.

```bash
git clone https://github.com/mael-lczz/StoryCraft.git
cd StoryCraft
cargo run --release
```

Pour fabriquer `dist/StoryCraft.app` avec son icône (macOS) :

```bash
cargo xtask bundle
```

L'app est signée localement (ad hoc) et n'est pas notariée par Apple. Sur un autre Mac, si elle est bloquée au premier lancement, l'autoriser dans Réglages Système › Confidentialité et sécurité (« Ouvrir quand même »). `packaging/macos/release.sh` fabrique l'app et son DMG, sans noms de dossiers locaux dans l'exécutable. Sous Windows et Linux, `cargo build --release` produit l'exécutable `target/release/storycraft`.

## Tester

```bash
cargo test --workspace
```

```bash
cargo run --release -p storycraft-core --example export_matrice -- sortie
```

La seconde commande exporte une soixantaine de PDF (portrait, paysage, tous les ratios, 1 à 9 cases) et leur aperçu. `packaging/verif/pdfcheck.swift` les compare avec le moteur PDF de macOS.

## Prise en main

- **Plans** : liste à gauche, à glisser pour réordonner. Clic sur un champ de la page pour écrire, Tab pour passer au suivant.
- **Presets** : en bas à droite. Glisser dans une case, ou double-clic pour le plan actif. « Enregistrer comme preset » garde une sélection dans « Mes presets ».
- **Outils** : sélection V, sélection directe A, plume P, ligne \, rectangle M, ellipse L, polygone O, texte T, main H, zoom Z. Double-clic pour entrer dans un groupe, un texte ou le recadrage d'une image.
- **Mise en page** : onglets Page et Champs.
- **Images** : icône de la barre d'outils, ou glisser un fichier depuis le Finder sur une case.

## Où sont les fichiers

| Quoi | Où |
|---|---|
| Projet `.storycraft` | zip : `project.json` + `images/` |
| Réglages, modèles, presets personnels, récupération | `~/Library/Application Support/StoryCraft` (macOS), `%APPDATA%\StoryCraft` (Windows), `~/.local/share/StoryCraft` (Linux) |

La sauvegarde automatique écrit dans le fichier du projet quatre secondes après la dernière modification (menu Fichier pour la désactiver). Un projet jamais enregistré est copié dans `recuperation` et proposé au lancement suivant.

## Code

| Dossier | Rôle |
|---|---|
| `crates/core` | Modèle, mise en page, presets, PDF, fichiers. Une même liste d'affichage sert à l'aperçu (`raster.rs`, tiny-skia) et au PDF (`pdf.rs`, krilla) |
| `crates/ui` | Interface egui et tests de bout en bout |
| `apps/storycraft` | Lanceur |
| `xtask` | Icônes et bundle macOS |

## Licence

StoryCraft est publié sous licence [PolyForm Noncommercial 1.0.0](LICENSE). Vous pouvez l'utiliser, l'étudier, le modifier et le partager à des fins **non commerciales**. Tout usage commercial demande une autorisation.

Les polices, icônes et portions de code venant de projets tiers gardent leur licence : voir [NOTICE.md](NOTICE.md).

© 2026 mael_lczz
