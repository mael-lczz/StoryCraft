# Icône de StoryCraft

**Créature :** un hérisson gravé, tête et épaules, tourné de trois quarts vers la gauche. Deux de ses
piquants sont des crayons : il dessine ses propres cases.

**Style :** celui de la famille ArtCraft. Portrait façon gravure, plein cadre, sans médaillon, le corps
sort de la tuile.

**Palette** (exactement trois couleurs) :

| Couleur | Code | Rôle |
|---|---|---|
| Encre | `#0b0b0c` | traits, ombres et contours |
| Papier | `#efe9dc` | l'animal |
| Abricot StoryCraft | `#ff8f3f` | le fond plein cadre |

**Tuile :** `viewBox="0 0 512 512"`, carré arrondi `rx=112`, dessin rogné dessus. Les fichiers macOS
ajoutent la marge d'Apple (tuile = 824/1024 du canevas) ; Windows et Linux utilisent la tuile bord à bord.

**Provenance :** dessin original, réalisé pour StoryCraft par le script `packaging/icon/generate.py`
(contours posés à la main en courbes de Bézier, piquants et pelage semés par champ d'orientation, graine
fixe). Rien n'est calqué ni repris d'une autre image, aucun générateur d'images n'a été utilisé. Les
icônes des autres applications ArtCraft n'ont servi que de référence de style.

## Fichiers

| Fichier | Contenu |
|---|---|
| `storycraft.svg` | dessin de référence |
| `storycraft-small.svg` | variante simplifiée, pour 32 px et moins |
| `storycraft-1024.png` | tuile bord à bord, 1024 px |
| `storycraft-macos-512.png` | tuile avec la marge d'Apple, 512 px (icône du Dock à l'exécution) |
| `storycraft.icns` | icônes macOS de 16 à 1024 px (`cargo xtask bundle`) |
| `storycraft.ico` | icônes Windows de 16 à 256 px (`apps/storycraft/build.rs`) |
| `hicolor/<taille>/apps/storycraft.png` | icônes de thème Linux, de 16 à 512 px |

## Régénérer

Ne pas retoucher les SVG à la main : ils sont produits par le script.

```sh
python3 -I packaging/icon/generate.py   # écrit les deux SVG
cargo xtask icons                       # écrit PNG, ICO et ICNS (iconutil, macOS)
```
