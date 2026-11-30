# StoryCraft

**Des storyboards vectoriels sur A4, hors ligne et sans compte.**

StoryCraft est une application native écrite en Rust (egui). Elle vise d'abord macOS ; le code est prévu pour compiler aussi sous Windows et Linux. L'interface est en français et en anglais, et d'autres langues peuvent s'ajouter.

*[Read in English](README.md)*

Version 0.2.0. Projet indépendant, dans les conventions de la suite ArtCraft, non affilié à ArtCraft.

---

## Ce que fait l'app

### Mise en page
- Page A4, portrait ou paysage, 1, 2, 4, 6 ou 9 cases par page.
- Ratio d'image : 16:9, 9:16, 4:3, 1:1, 4:5, 2.39:1 ou personnalisé.
- Titre du projet et pagination sur chaque page. Un triangle orange signale un texte qui ne tient pas en entier.
- Modèles de mise en page enregistrables. La fenêtre « Nouveau projet » montre les modèles, un aperçu en direct et toutes les options.
- Chaque projet a sa langue (pages et champs), séparée de celle de l'interface.

### Plans et champs
- Numéro automatique (modifiable), durée par plan et durée totale.
- Séquences : regrouper les plans, les numéroter 1A, 1B…, voir la durée de chacune.
- Sélection de plusieurs plans (Maj ou Cmd+clic) pour les déplacer, les dupliquer, les supprimer ou changer un champ dans tous.
- Champs sous l'image : action, texte, voix off, musique, SFX, transition.
- Champs techniques : valeur, hauteur, mouvement, focale, raccord, avec suggestions et saisie libre.
- Champs à afficher, masquer, renommer, réordonner, ajouter ou supprimer, en texte libre ou en liste.

### Dessin et presets
- Plume, ligne, rectangle, ellipse, polygone, texte, sélection et sélection directe.
- Magnétisme aux bords et aux centres de la case et des autres objets, avec repères. Alignement et répartition des objets.
- Import d'image avec recadrage dans la case.
- 113 presets à glisser dans les cases : personnages, flèches, cadres et décor. Ils restent modifiables, et une sélection peut devenir un preset personnel.

### Fichiers
- Projets `.storycraft`, sauvegarde automatique, récupération, projets récents avec vignettes.
- Export PDF vectoriel, fidèle à l'aperçu, de toutes les pages ou d'une partie.
- Export des plans en PNG ou JPG, liste de plans en CSV.

### Agents IA
- Serveur MCP intégré : un agent IA crée, dessine et exporte un storyboard dans l'app ouverte, en direct. Voir [Agents IA (MCP)](#agents-ia-mcp).

## Installation (macOS)

Téléchargez `StoryCraft-<version>.zip` depuis la **[dernière version](https://github.com/mael-lczz/StoryCraft/releases/latest)**, ouvrez-le, puis déplacez **StoryCraft** dans le dossier **Applications**. Il faut un Mac à puce Apple (M1 ou plus récent) et macOS 11 ou plus récent.

L'app n'est pas notariée par Apple. Si macOS la bloque au premier lancement, autorisez-la dans Réglages Système › Confidentialité et sécurité (« Ouvrir quand même »).

## Compiler et lancer

Il faut Rust 1.95 ou plus récent ([rustup.rs](https://rustup.rs)) et, sur macOS, les outils Xcode.

```bash
git clone https://github.com/mael-lczz/StoryCraft.git
cd StoryCraft
cargo run --release
```

Pour fabriquer `dist/StoryCraft.app` avec son icône (macOS) :

```bash
cargo xtask bundle
```

L'app est signée localement (ad hoc). `packaging/macos/release.sh` fabrique l'app et le zip publié dans les versions, sans noms de dossiers locaux dans l'exécutable. Sous Windows et Linux, `cargo build --release` produit l'exécutable `target/release/storycraft`.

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
- **Séquences** : sélectionner des plans dans la liste, puis « Plan › Nouvelle séquence… ». Double-clic sur son nom pour la renommer, glisser pour déplacer tous ses plans.
- **Magnétisme** : l'aimant en bas à droite. Cmd (Ctrl) pendant le geste le suspend.
- **Paramètres** : ⌘, ou la roue dentée : langues, valeurs par défaut, agents IA.
- **Images** : icône de la barre d'outils, ou glisser un fichier depuis le Finder sur une case.

## Agents IA (MCP)

StoryCraft contient un serveur MCP. Claude, Claude Code, Codex, Cursor, VS Code, Windsurf, Gemini CLI ou LM Studio peuvent créer et dessiner un storyboard dans l'app ouverte, sous vos yeux. L'app s'ouvre seule au premier appel.

### Connecter un agent

1. Déplacez StoryCraft dans Applications et ouvrez-la : les agents retiennent l'emplacement de l'app.
2. Au premier lancement, l'app détecte les agents installés. Cliquez sur « Connecter ». Cela reste disponible dans les paramètres, page « Agents IA (MCP) ».
3. Redémarrez l'agent et demandez-lui, par exemple, « Fais-moi un storyboard de 6 plans dans StoryCraft ».

Pour un autre agent, « Copier la configuration » dans cette page donne le texte à coller dans ses réglages MCP :

```json
{
  "mcpServers": {
    "storycraft": {
      "command": "/Applications/StoryCraft.app/Contents/MacOS/StoryCraft",
      "args": ["mcp"]
    }
  }
}
```

### Ce que l'agent peut faire

| Domaine | Outils |
|---|---|
| Projet | `get_project`, `new_project`, `open_project`, `save_project` |
| Export | `export_pdf`, `export_images`, `export_csv` |
| Mise en page et champs | `list_templates`, `set_layout`, `set_fields` |
| Plans | `get_shot`, `add_shots`, `update_shots`, `move_shot`, `duplicate_shot`, `delete_shots`, `set_sequences` |
| Dessin | `list_presets`, `draw`, `update_items`, `delete_items` |
| Contrôle | `render` (PNG d'un plan ou d'une page), `undo` |

### Sécurité

- Rien n'est écrit dans les réglages d'un agent sans votre accord (la fenêtre ou la commande ci-dessous), sauf pour mettre à jour l'entrée de StoryCraft si vous déplacez l'app. Le reste du fichier est conservé.
- Chaque modification de l'agent dans le projet ouvert s'annule avec ⌘Z.
- Par défaut, les outils refusent de remplacer un fichier existant ou un projet modifié et jamais enregistré.
- Le canal entre l'agent et l'app est local (`127.0.0.1`) et protégé par un jeton. StoryCraft n'envoie rien sur le réseau, mais un agent connecté lit le projet ouvert et peut le transmettre à son service d'IA.

### En ligne de commande

```bash
/Applications/StoryCraft.app/Contents/MacOS/StoryCraft mcp install
```

| Commande | Effet |
|---|---|
| `mcp` | Lance le serveur (c'est ce que les agents exécutent) |
| `mcp install` | Connecte tous les agents détectés |
| `mcp remove` | Les déconnecte |
| `mcp status` | Affiche les agents connus et leur état |
| `mcp --headless` | Lance le serveur sans ouvrir l'app |

## Où sont les fichiers

| Quoi | Où |
|---|---|
| Projet `.storycraft` | zip : `project.json` + `images/` |
| Réglages, modèles, presets personnels, récupération | `~/Library/Application Support/StoryCraft` (macOS), `%APPDATA%\StoryCraft` (Windows), `~/.local/share/StoryCraft` (Linux) |

La sauvegarde automatique écrit dans le fichier du projet quatre secondes après la dernière modification (menu Fichier ou paramètres pour la désactiver). Un projet jamais enregistré est copié dans `recuperation` et proposé au lancement suivant.

Un projet ouvert dans la version 0.2 s'enregistre dans un nouveau format que la version 0.1 ne sait pas lire.

## Code

| Dossier | Rôle |
|---|---|
| `crates/core` | Modèle, mise en page, presets, PDF, fichiers. Une même liste d'affichage sert à l'aperçu (`raster.rs`, tiny-skia) et au PDF (`pdf.rs`, krilla) |
| `crates/mcp` | Serveur MCP, canal avec l'app, connexion aux agents |
| `crates/ui` | Interface egui et tests de bout en bout |
| `apps/storycraft` | Lanceur |
| `xtask` | Icônes et bundle macOS |

## Ajouter une langue

1. Copier `crates/core/locales/en.json` en `<code>.json` et traduire les valeurs (les clés françaises ne changent pas, ni les mots entre accolades).
2. Ajouter une ligne à `LANGS` dans `crates/core/src/i18n.rs`.

`cargo test --workspace` liste les textes oubliés. L'interface, les champs des projets, les presets et les outils MCP suivent.

## Licence

StoryCraft est publié sous licence [PolyForm Noncommercial 1.0.0](LICENSE). Vous pouvez l'utiliser, l'étudier, le modifier et le partager à des fins **non commerciales**. Tout usage commercial demande une autorisation.

Les polices, icônes et portions de code venant de projets tiers gardent leur licence : voir [NOTICE.md](NOTICE.md).

© 2026 mael_lczz
