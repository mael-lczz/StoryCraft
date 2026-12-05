# StoryCraft

**Des storyboards vectoriels, prêts à imprimer ou à présenter, hors ligne et sans compte.**

StoryCraft est une application native écrite en Rust (egui). Elle vise d'abord macOS ; le code est prévu pour compiler aussi sous Windows et Linux. L'interface est en français et en anglais, et d'autres langues peuvent s'ajouter.

*[Read in English](README.md)*

Version 0.6.0. Projet indépendant, dans les conventions de la suite ArtCraft, non affilié à ArtCraft.

---

## Ce que fait l'app

### Mise en page
- Page A4, A3, US Letter ou écran 16:9, portrait ou paysage, 1, 2, 4, 6 ou 9 cases par page.
- Ratio d'image : 16:9, 9:16, 4:3, 1:1, 4:5, 2.39:1 ou personnalisé.
- Titre du projet et pagination sur chaque page. Un triangle orange signale un texte qui ne tient pas en entier.
- Modèles par usage (publicité, clip, vertical réseaux sociaux, court métrage, interview) et modèles de mise en page enregistrables. La fenêtre « Nouveau projet » montre les modèles, un aperçu en direct et toutes les options.
- Chaque projet a sa langue (pages et champs), séparée de celle de l'interface.

### Plans et champs
- Numéro automatique (modifiable), durée par plan et durée totale.
- Séquences : regrouper les plans, les numéroter 1A, 1B…, voir la durée de chacune.
- Statut par plan (à faire, validé, tourné), avec une couleur.
- Durée visée par projet et par séquence, avec le dépassement. Temps de voix estimé par plan, par un simple calcul, avec une alerte si la voix est trop longue.
- Plan de tournage : les plans par jour et par lieu, sans changer l'ordre de l'histoire. Liste de plans imprimable, avec vignettes et cases à cocher.
- Révisions : envoyer une « V1 », suivre ce qui change ensuite, comparer plan par plan, reprendre un plan, imprimer les changements.
- Contrôle du projet avant export : cases vides, durées manquantes, textes coupés, voix trop longues.
- Vue grille de tous les plans, pour les réordonner visuellement.
- Rechercher et remplacer dans tous les champs, séquences et textes dessinés compris.
- Copie de plans d'un projet à un autre, avec dessins, images, champs et séquences.
- Sélection de plusieurs plans (Maj ou Cmd+clic) pour les déplacer, les dupliquer, les supprimer ou changer un champ dans tous.
- Champs sous l'image : action, texte, voix off, musique, SFX, transition.
- Champs techniques : valeur, hauteur, mouvement, focale, raccord, avec suggestions et saisie libre.
- Champs à afficher, masquer, renommer, réordonner, ajouter ou supprimer, en texte libre ou en liste.

### Dessin et presets
- Plume, ligne, rectangle, ellipse, polygone, texte, sélection et sélection directe.
- Magnétisme aux bords et aux centres de la case et des autres objets, avec repères. Alignement et répartition des objets.
- Opacité par objet, pipette, palette de couleurs par projet.
- Repères de composition (tiers, zones sûres, 9:16 compris) et calque fantôme du plan précédent : à l'écran seulement, jamais exportés.
- Import d'image avec recadrage dans la case ; plusieurs images d'un coup, une par plan ; collage d'images, de textes et de fichiers.
- 130 presets à glisser dans les cases : personnages, flèches, cadres, décor, et vue de dessus pour les plans au sol. Ils restent modifiables, et une sélection peut devenir un preset personnel.
- Gabarits, comme dans InDesign : des objets dessinés une fois (un décor, un personnage) et partagés par plusieurs plans. On modifie le gabarit, tous les plans qui l'utilisent changent. Un plan peut recevoir plusieurs gabarits, chacun placé, agrandi et retourné à sa façon (plan large ou gros plan). ⇧⌘+clic libère un objet du gabarit dans ce plan seulement ; « Rétablir » le relie de nouveau ; « Détacher du gabarit » transforme tout en objets ordinaires. Un gabarit peut s'appuyer sur un autre (les boucles sont refusées).
- Plan au sol par séquence (un pour tout le projet sinon), dessiné avec les mêmes outils : caméras avec leur angle de champ, personnages orientés, déplacements, murs, portes, fenêtres, meubles, lumières. Une caméra liée à un plan affiche son numéro, qui suit la numérotation ; un clic mène au plan. L'axe des 180° entre deux personnages signale, à l'écran, les caméras qui le franchissent. Imprimé dans le PDF, en option, avant les plans de la séquence.
- Grille de perspective par plan : un, deux ou trois points de fuite, y compris hors de la case. Plume, ligne, rectangle et déplacements s'alignent sur les fuyantes (Cmd suspend). Copie vers d'autres plans ou toute la séquence, densité et opacité réglables. Jamais exportée.
- Presets personnels en dossiers, dans un dossier à ouvrir dans le Finder. Import de SVG, AI et PDF (en tracés modifiables quand c'est possible), PNG, JPG et autres images ; partage en un seul fichier `.storypresets`.

### Fichiers
- Plusieurs projets ouverts à la fois, chacun dans son onglet, avec son historique d'annulation, sa sélection et sa vue.
- Projets `.storycraft`, sauvegarde automatique au délai réglable, récupération, historique de versions dans le fichier du projet, projets récents avec vignettes. Les images importées sont aussi dans le fichier.
- Export PDF vectoriel, fidèle à l'aperçu, de toutes les pages ou d'une partie.
- PDF de présentation : couverture, logo, champs techniques masqués.
- Timeline DaVinci Resolve (FCPXML ou EDL) : une image par plan à sa durée, séquences en marqueurs.
- Export des plans en PNG ou JPG. Liste de plans en CSV, à exporter et à importer.

### Espace de travail
- Panneaux (Propriétés, Plan, Page, Champs, Presets, Calques, Gabarits et liste des plans) à déplacer, regrouper en onglets, empiler, redimensionner, replier et fermer ; le menu « Fenêtre » les rouvre.
- Panneaux flottants, comme dans Illustrator ou Photoshop, gardés dans la fenêtre de l'app. Glissé vers un bord ou un autre panneau, un panneau s'y raccroche, avec un aperçu de l'emplacement.
- Espaces de travail : enregistrer, renommer, supprimer, rétablir, choisir dans le menu « Fenêtre » ou par raccourci (⌥⌘1 à ⌥⌘4 pour ceux fournis). Fournis : Par défaut, Dessin, Découpage, Tournage. La disposition est gardée d'un lancement à l'autre.

### Paramètres
- Thème sombre ou clair, couleur d'accentuation au choix, dossiers par défaut, presets, raccourcis clavier modifiables, langue de l'interface.
- Vérification des mises à jour, désactivée par défaut : l'app prévient d'une nouvelle version et ne l'installe que sur un clic. Voir [Confidentialité](#confidentialité).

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

La seconde commande exporte environ 110 PDF (tous les formats de page, portrait, paysage, tous les ratios, 1 à 9 cases, gabarits et plans au sol) et leur aperçu. `packaging/verif/pdfcheck.swift` les compare avec le moteur PDF de macOS.

## Prise en main

- **Plans** : liste à gauche, à glisser pour réordonner. Clic sur un champ de la page pour écrire, Tab pour passer au suivant.
- **Presets** : en bas à droite. Glisser dans une case, ou double-clic pour le plan actif. « Enregistrer comme preset » garde une sélection dans « Mes presets ».
- **Outils** : sélection V, sélection directe A, plume P, ligne \, rectangle M, ellipse L, polygone O, texte T, pipette I, main H, zoom Z. Double-clic pour entrer dans un groupe, un texte ou le recadrage d'une image.
- **Mise en page** : onglets Page et Champs.
- **Séquences** : sélectionner des plans dans la liste, puis « Plan › Nouvelle séquence… ». Double-clic sur son nom pour la renommer, glisser pour déplacer tous ses plans.
- **Magnétisme** : l'aimant en bas à droite. Cmd (Ctrl) pendant le geste le suspend.
- **Plan de tournage** : l'icône de calendrier en bas à droite, ou ⌥⌘P. Glisser des plans vers un jour ou un lieu ; « Imprimer la liste… » exporte le tableau.
- **Révisions** : dans la fenêtre d'export PDF, cocher « Envoyer comme V1 ». Ensuite, « Fichier › Révisions… » compare et reprend.
- **Vérifier le projet** : « Fichier › Vérifier le projet… ».
- **Repères et calque fantôme** : l'icône de grille en bas à droite, à côté de la vue grille.
- **Copier des plans** : ⌘K, puis ⇧⌘K dans ce projet ou un autre. « Fichier › Importer » reprend aussi des plans d'un autre projet, un découpage CSV ou plusieurs images.
- **Rechercher et remplacer** : ⌘F.
- **Paramètres** : ⌘, ou la roue dentée : thème et couleur d'accentuation, langues, enregistrement, presets, raccourcis, valeurs par défaut, agents IA.
- **Images** : icône de la barre d'outils, ou glisser un fichier depuis le Finder sur une case.
- **Panneaux et espaces de travail** : glisser un onglet pour le déplacer, le regrouper ou le détacher ; clic droit sur un onglet pour le fermer ou le détacher ; ▼ replie une pile. « Fenêtre » rouvre les panneaux et contient les espaces de travail.
- **Gabarits** : panneau « Gabarits ». « Depuis la sélection » fait des objets choisis un gabarit appliqué au plan. Glisser un gabarit sur un plan (sur la sélection, ou sur un en-tête de séquence pour toute la séquence) ; double-clic pour le dessiner, « Terminé » pour revenir aux pages. Le placement propre à chaque plan (position, taille, miroir) est dans l'onglet « Plan ».
- **Plan au sol** : l'icône de plan en bas à droite, ou ⌥⌘B, ouvre le plan au sol de la séquence du plan actif (clic droit pour les autres). Presets « Vue de dessus ». Une caméra sélectionnée se lie à un plan dans « Propriétés » ; deux personnages sélectionnés y donnent l'axe des 180°. Dans l'export PDF, cocher « Plans au sol avant leur séquence ».
- **Grille de perspective** : onglet « Plan », 1, 2 ou 3 points ; glisser les points de fuite sur la page. ⌥⌘R affiche ou masque les grilles.
- **Onglets** : « Nouveau » et « Ouvrir » ajoutent un onglet ; la barre d'onglets apparaît dès le deuxième projet. ⌥⌘→ et ⌥⌘← passent d'un onglet à l'autre, « Fenêtre » les liste, ⌘W ferme celui affiché (clic du milieu ou croix pour un autre). En quittant un onglet, ses modifications sont écrites dans son fichier si l'enregistrement automatique est actif, sinon dans une copie de récupération. Ouvrir un fichier déjà ouvert affiche son onglet. La maison montre l'accueil sans rien fermer.

## Agents IA (MCP)

StoryCraft contient un serveur MCP. Claude, Claude Code, Codex, Cursor, VS Code, Windsurf, Gemini CLI ou LM Studio peuvent créer et dessiner un storyboard dans l'app ouverte, sous vos yeux. L'app s'ouvre seule au premier appel. Avec plusieurs onglets, l'agent travaille sur celui affiché ; un projet qu'il crée ou ouvre prend un nouvel onglet.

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
| Export | `export_pdf`, `export_images`, `export_csv`, `export_timeline`, `export_shot_list` |
| Import | `import_csv`, `import_images`, `import_shots` |
| Mise en page et champs | `list_templates`, `set_layout`, `set_fields` |
| Plans | `get_shot`, `add_shots`, `update_shots`, `move_shot`, `duplicate_shot`, `delete_shots`, `set_sequences`, `set_schedule`, `find_replace` |
| Dessin | `list_presets`, `draw`, `update_items`, `delete_items` (dans un plan, un gabarit ou un plan au sol) |
| Gabarits, plans au sol, perspective | `add_master`, `update_master`, `apply_master`, `floor_plan`, `set_perspective` |
| Contrôle | `render` (PNG d'un plan ou d'une page), `check_project`, `get_changes`, `undo` |

### Sécurité

- Rien n'est écrit dans les réglages d'un agent sans votre accord (la fenêtre ou la commande ci-dessous), sauf pour mettre à jour l'entrée de StoryCraft si vous déplacez l'app. Le reste du fichier est conservé.
- Chaque modification de l'agent dans le projet ouvert s'annule avec ⌘Z.
- Par défaut, les outils refusent de remplacer un fichier existant ou un projet modifié et jamais enregistré.
- Le canal entre l'agent et l'app est local (`127.0.0.1`) et protégé par un jeton. StoryCraft n'envoie rien de vos projets sur le réseau, mais un agent connecté lit le projet ouvert et peut le transmettre à son service d'IA.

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
| Projet `.storycraft` | zip : `project.json` + `images/` + `past/` (historique de versions et révisions) |
| Réglages, disposition des panneaux et espaces de travail (`layout.json`), modèles, presets personnels (dossier au choix), récupération | `~/Library/Application Support/StoryCraft` (macOS), `%APPDATA%\StoryCraft` (Windows), `~/.local/share/StoryCraft` (Linux) |

La sauvegarde automatique écrit dans le fichier du projet quatre secondes après la dernière modification (délai et désactivation dans les paramètres). Un projet jamais enregistré est copié dans `recuperation` et proposé au lancement suivant.

Une version du projet est gardée à l'enregistrement, puis toutes les dix minutes de travail (« Fichier › Historique des versions… »). L'historique et les révisions sont dans le fichier du projet : ils le suivent s'il est déplacé ou envoyé. « Fichier › Copie à envoyer, sans historique… » en enregistre une copie sans eux. L'historique que la version 0.3 gardait sur l'ordinateur passe dans le fichier au premier enregistrement.

Un projet ouvert à partir de la version 0.5 s'enregistre dans un nouveau format (gabarits, plans au sol, grilles de perspective) que les versions précédentes ne savent pas lire. Les projets des versions 0.1 à 0.4 s'ouvrent tels quels. Un projet d'une version plus récente ne s'ouvre pas : l'app le dit et propose de chercher la mise à jour.

Les images importées de plus de 4096 px sont réduites, et certains formats sont convertis : gardez vos originaux.

## Confidentialité

StoryCraft fonctionne hors ligne. Son seul accès au réseau est la vérification des mises à jour, désactivée par défaut : si vous l'activez (une fois par jour) ou cliquez sur « Vérifier maintenant », l'app demande à GitHub la dernière version, avec le `curl` du système. Elle prévient seulement : rien n'est téléchargé ni installé sans un clic sur « Installer et redémarrer » (macOS). Le fichier vient alors des versions de ce dépôt ; son empreinte, sa signature, son identifiant et sa version sont contrôlés avant de remplacer l'app. La requête ne contient rien sur vous ni sur vos projets ; comme pour toute requête, GitHub voit votre adresse IP.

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
