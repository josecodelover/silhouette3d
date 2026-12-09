# Silhouette3D

Logiciel libre, hors ligne et sans compte : on pose un objet **plat** sur une feuille blanche,
on le prend en photo, et Silhouette3D recrée l'objet en 3D (contour et trous) avec l'épaisseur voulue.
Utile pour refaire une cale, un joint, une rondelle, une équerre, un gabarit…

Le code de détection reprend celui de [TraceTiroir](https://github.com/josecodelover/tracetiroir).

## Utilisation

1. Posez l'objet à plat sur une feuille blanche (A4 par défaut), sur un fond plus sombre.
2. Photographiez **du dessus**, feuille entière visible, de préférence de loin avec zoom
   (moins de perspective) et en lumière diffuse (pas d'ombre dans les trous).
3. Lancez `silhouette3d.exe`, ouvrez ou glissez-déposez la photo.
   - **Onglet 1** : vérifiez/ajustez les 4 coins de la feuille (ils sont affinés au dixième de pixel).
   - **Onglet 2** : objets détectés (bleu), contours (orange), trous (jaune), numérotés.
     - **Mesurer** : deux clics donnent une cote, les clics s'accrochent aux contours.
     - **Ignorer** : exclut un objet (règle, tache…).
     - **Ajouter / Gommer** : corrige la détection au pinceau (Ctrl+Z annule).
   - **Étalonnage** (panneau de gauche) : saisissez la valeur réelle de la cote mesurée
     (pied à coulisse) puis « Recaler l'échelle » ; toute la pièce est corrigée.
   - **Contour** : correction de taille ± (ex. −0,1 mm pour du jeu, ou si l'ombre déborde),
     simplification, lissage.
   - **Pièces** : épaisseur par défaut et épaisseur propre à chaque objet ; dimensions de chaque pièce.
   - **Onglet 3** : aperçu 3D.
4. Exportez en **STL** (un seul fichier, ou un fichier par pièce), **SVG** ou **DXF** (1:1).

Une pièce par objet. Les trous qui laissent voir le papier sont reproduits ; cochez
« Silhouette pleine » pour les ignorer.

## Ligne de commande

```
silhouette3d --cli photo.jpg sortie.stl [--epaisseur 3] [--objet 2=1,5] [--correction -0,1] [--echelle 1,002] [--pleins] [--seuil] [--separes] [--papier a4|a3|a5|letter|legal]
```
Produit aussi `sortie.svg`, `sortie.controle.png` (contours) et `sortie.apercu.png` (3D).
`--separes` écrit `sortie_1.stl`, `sortie_2.stl`… ; `--seuil` détecte par seuil de luminosité
au lieu des bords nets.

`silhouette3d --demo test.jpg` génère une photo synthétique de test (équerre percée, rondelle,
étoile, plaque en L avec fente).

## Compilation

```
cargo build --release
```
L'exécutable est dans `target/release/silhouette3d.exe`.

## Précision

Sur la photo de démonstration, les cotes sortent à ±0,2 mm (80 × 50 mm → 80,1 × 50,1 ; trou de 8,17 → 8,19).
Sur une vraie photo, la perspective et l'épaisseur de l'objet ajoutent de l'erreur :
l'étalonnage sur une cote mesurée la corrige en grande partie.

## Fonctionnement

1. Feuille : seuillage d'Otsu → plus grande zone claire → quadrilatère d'aire maximale, puis
   chaque bord est localisé au maximum du gradient (sous-pixel) et ajusté par une droite.
2. Redressement par homographie à 8 px/mm (l'échelle vient de la taille connue de la feuille).
3. Segmentation par bords nets (Canny) ou seuil ; les zones fermées qui montrent le papier
   restent des trous.
4. Correction de taille : pixels entiers sur le masque, fraction restante en décalant les contours ;
   extraction des contours, Douglas-Peucker + lissage de Chaikin, mise à l'échelle d'étalonnage.
5. Maillage étanche par pièce : faces haut/bas triangulées (earcut, avec trous) + parois.
