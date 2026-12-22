# rustycursor : document de conception

Date : 22 décembre 2026. Statut : à valider. Rien n'est encore codé.

Légende : **[décidé]** vient de la conversation. **[mon choix]** est une décision de Claude, à contester librement.

## 1. But

rustycursor est un addon public pour rustyfiles. Il permet de changer le curseur de Windows en un clic, à partir d'une galerie de plusieurs packs, en créditant les auteurs et en donnant la source de chaque pack.

Pourquoi : installer un pack aujourd'hui demande de trouver un `.zip`, de lancer un `.inf` en administrateur et de fouiller dans les Propriétés de la souris. Le catalogue de rustyfiles ne contient aucun addon de curseur (vérifié le 22 décembre 2026).

### Objectifs de la v1

- Une galerie de packs avec aperçu, auteur, licence et lien vers la source. **[décidé]**
- Installer et appliquer un pack en un clic. **[décidé]**
- Importer un pack depuis un `.zip` ou un dossier. **[décidé]**
- Revenir aux curseurs d'avant. **[décidé]**
- Changer de pack avec le thème clair ou sombre de Windows, en option. **[décidé]**
- Être publié pour tous les utilisateurs de rustyfiles. **[décidé]**

### Hors de la v1

- Réglage de la taille, création de curseurs, effets. rustyfiles a déjà le flou de mouvement et la secousse.
- Versions arm64 et macOS. **[mon choix]**

### Ce qui serait un échec

- Un utilisateur coincé avec des curseurs cassés ou invisibles.
- Un pack redistribué sans que sa licence le permette, ou sans crédit.
- Une demande de droits administrateur.
- L'exécution d'un fichier venant d'un pack.

## 2. Contraintes de rustyfiles

Lues dans `crates/rf-app/src/addons.rs` et `addons_page.rs` du dépôt `gelenmedya/rustyfiles`.

- Un addon est un programme séparé. Le `.zip` publié doit contenir `rustycursor.exe` à sa racine, sinon l'installation est refusée.
- rustyfiles installe dans `%LOCALAPPDATA%\rustyfiles-addons\rustycursor\<version>\`. Une mise à jour supprime les anciennes versions : rien de durable ne doit être stocké là, et aucun chemin permanent ne doit y pointer.
- La suppression de l'addon efface ce dossier, mais pas les données rangées ailleurs.
- L'entrée dans `addons.json` demande `id`, `name`, `version`, `license`, `source` et, dans `files.x64`, `url`, `sha256` et `size`. Pour un addon communautaire : `by: "community"` et `author`. On ajoute `experimental: true`, `icon`, `summary`, `description`, `usage` et `screenshots`.
- `RUSTYFILES_ADDONS_MANIFEST` accepte une URL ou un chemin de fichier. C'est prévu pour les tests, et cela **remplace** la liste officielle. Le fichier de test doit donc reprendre aussi les autres addons.

## 3. Ce que voit l'utilisateur

Une seule fenêtre, au style de rustyfiles, en clair ou en sombre selon Windows. Interface en français et en anglais, selon la langue de Windows, anglais par défaut. **[mon choix]**

**En haut** : le pack actif, un bouton « Restaurer » et un bouton « Importer ».

**Galerie** : une carte par pack, avec nom, auteur, licence, aperçu et lien « Source ». Les packs installés viennent en premier. Une famille à plusieurs variantes tient sur une carte, avec un choix de variante.

Le bouton de la carte dépend de l'état :

| État | Bouton |
|---|---|
| Téléchargeable, pas installé | Installer et appliquer |
| Installé | Appliquer, et Supprimer dans un menu |
| Actif | Actif (inactif au clic) |
| Lien seulement | Ouvrir la page, puis importer le fichier |

**Packs déjà présents** : au premier lancement, la galerie montre aussi les modèles de Windows et ceux enregistrés sur le PC, lus dans `Control Panel\Cursors\Schemes` de `HKCU` et de `HKLM`. rustycursor peut les appliquer, jamais les supprimer.

**Importer** : déposer un `.zip` ou un dossier sur la fenêtre, ou passer par le bouton. Un écran montre les curseurs reconnus par rôle. L'utilisateur peut corriger un rôle avant de valider. Si l'archive contient plusieurs packs, il choisit lesquels garder.

**Clair/sombre** : un interrupteur, désactivé par défaut, et deux listes, « Pack en clair » et « Pack en sombre ».

**Restaurer** propose deux choix : « Mes curseurs d'avant » (les derniers curseurs choisis sans rustycursor) et « Curseurs Windows par défaut ». Les deux coupent le suivi du thème, qui sinon les annulerait.

## 4. Catalogue des packs

Un fichier `packs.json` dans le dépôt GitHub de rustycursor. Une copie est intégrée au programme et sert hors connexion. Ajouter un pack ne demande donc pas de nouvelle version du programme. **[décidé]**

Champs d'une famille : `id`, `name`, `author`, `license`, `source`, `mode` (`download` ou `link`), `variants`. Champs d'une variante : `id`, `name`, `url`, `sha256`, `size`, `preview`.

Règle : `download` seulement si la licence autorise la redistribution. Sinon `link`, sans aperçu et sans copie des fichiers. **[décidé]**

### Familles au lancement

Licences lues par l'API GitHub, fichiers Windows présents dans les releases indiquées.

| Famille | Dépôt | Release | Licence | Mode |
|---|---|---|---|---|
| Bibata | `ful1e5/Bibata_Cursor` | v2.0.7 | GPL-3.0 | download |
| BreezeX | `ful1e5/BreezeX_Cursor` | v2.0.1 | GPL-3.0 | download |
| Google Cursor | `ful1e5/Google_Cursor` | v2.0.0 | GPL-3.0 | download |
| Fuchsia | `ful1e5/fuchsia-cursor` | v2.0.1 | GPL-3.0 | download |
| Nordzy | `guillaumeboehm/Nordzy-cursors` | v2.4.0 | GPL-3.0 | download |
| macOS | `ful1e5/apple_cursor` | v2.0.1 | GPL-3.0 | download |
| Windows 11 Cursors Concept | page DeviantArt de jepriCreations | v2 | non confirmée | link |

- **macOS** : le dessin imite celui d'Apple. La famille est placée en dernier et se retire en modifiant `packs.json`.
- **jepriCreations** : passe en `download` seulement avec un accord écrit de l'auteur.

SHA-256 déjà calculés, un fichier par famille. Les autres variantes sont à calculer pendant le développement.

| Fichier | SHA-256 |
|---|---|
| `Bibata-Modern-Ice-Windows.zip` | `0045e40324da5b540b3bee260f53d0792df62be9cdef91655a024ae9f151bd04` |
| `BreezeX-Black-Windows.zip` | `6f9428a29ca73f66710ea26a1c8c6b80f6ad4bda628af1aef889e9c6335005e1` |
| `GoogleDot-Black-Windows.zip` | `10876e7c232e19e0805aba1aa2ca4393d047e8091cf3fe0266db567078bf2a71` |
| `Fuchsia-Red-Windows.zip` | `f9a4e06d3d9ac5b3958872cf88753b05a2d1697866e6b49755d97276e71993c4` |
| `Nordzy-cursors_windows.zip` | `1396ed4e6777a9965682abe4a2475b53c0de70f938612141943705b804f7f28b` |
| `macOS-Windows.zip` | `64a2c74780908954a2ec497f67919709280ebb8ebdf3e3b9336bac071589c9de` |

**Aperçus** : des images PNG dans le dépôt de rustycursor, pour les familles `download` seulement, avec l'auteur et la licence du pack indiqués à côté. Les `.zip` ne sont pas recopiés : ils viennent toujours du GitHub de l'auteur. **[mon choix]**

## 5. Moteur

### Installation

1. Télécharger en HTTPS et vérifier taille et SHA-256. Une différence arrête tout.
2. Extraire dans un dossier temporaire uniquement les `.cur`, `.ani` et `.inf`. Refuser les chemins absolus, les `..` et les archives de plus de 200 Mo décompressées. **[mon choix]**
3. Vérifier que chaque curseur retenu se charge avec `LoadCursorFromFile`.
4. Renommer le dossier vers `%LOCALAPPDATA%\rustycursor\packs\<id>\`. Une installation ratée ne laisse rien.

Les `.zip` de ful1e5 contiennent un dossier par taille (`Regular`, `Large`, `Extra-Large`, et `Small` pour Google Cursor). La v1 utilise `Regular`. **[mon choix]**

### Reconnaître le rôle de chaque fichier

Le `.inf` est lu comme du texte (UTF-8, UTF-16 ou ANSI), jamais exécuté. Les variables de `[Strings]` sont remplacées.

Ordre de confiance :

1. Les lignes `HKCU,"Control Panel\Cursors",<Rôle>,...`.
2. Le nom du fichier, avec une table d'alias qui inclut les fautes réelles : `Dgn1`, `Dng1`, `Diagonal_1`, `diagonal-resize-1`, `Unavailiable`, etc.
3. La position dans la ligne `Schemes`.

La position vient en dernier car elle est fausse dans certains packs. BreezeX, macOS et Fuchsia ne déclarent ni `No`, ni `SizeNWSE`, ni `SizeNESW` dans leurs lignes de rôle, et leur ligne `Schemes` n'est pas dans l'ordre attendu par Windows.

Ordre Windows des 17 rôles : `Arrow`, `Help`, `AppStarting`, `Wait`, `Crosshair`, `IBeam`, `NWPen`, `No`, `SizeNS`, `SizeWE`, `SizeNWSE`, `SizeNESW`, `SizeAll`, `UpArrow`, `Hand`, `Pin`, `Person`.

`Arrow` est obligatoire. Un autre rôle absent (Google Cursor et Nordzy n'ont pas `Pin` ni `Person`) reçoit une valeur vide, donc le curseur par défaut de Windows. Les noms inconnus (`precisionhair`, `Grab`, `Pan`, etc.) sont ignorés.

### Appliquer

1. Au tout premier usage, enregistrer l'état complet de `HKCU\Control Panel\Cursors` (valeurs et types) dans `backup.json`. Ce fichier n'est jamais écrasé ensuite. Si l'utilisateur choisit plus tard d'autres curseurs sans rustycursor, ils sont gardés à part dans `backup-later.json`, et ce sont eux que « Mes curseurs d'avant » remet. **[mon choix, après la relecture finale]**
2. Vérifier que tous les fichiers existent.
3. Écrire les 17 rôles en `REG_EXPAND_SZ`, le nom du modèle dans la valeur par défaut, et `Scheme Source` à 1.
4. Enregistrer le modèle dans `HKCU\Control Panel\Cursors\Schemes`, pour qu'il apparaisse dans les Propriétés de la souris. Si l'utilisateur a déjà un modèle de ce nom, le nôtre prend un numéro : le sien n'est ni remplacé ni supprimé.
5. Appeler `SystemParametersInfo(SPI_SETCURSORS, 0, NULL, 0)`. Le dernier paramètre doit être 0 : avec 3, l'appel a renvoyé un échec sur le PC de test.
6. En cas d'erreur, remettre les valeurs lues juste avant.

Supprimer le pack actif restaure d'abord « Mes curseurs d'avant ». `CursorBaseSize` n'est jamais modifié.

Point connu : sur le PC de test, `Pin` et `Person` affichaient encore le dessin de Windows après le rechargement, malgré un registre correct. À étudier pendant le développement, sans bloquer la v1.

### Clair/sombre

`rustycursor.exe --watch` tourne sans fenêtre, seulement si l'option est active. Il attend les changements de `AppsUseLightTheme` avec `RegNotifyChangeKeyValue`, sans interroger en boucle, et applique le pack choisi. Une seule copie tourne à la fois.

Le démarrage avec Windows passe par `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Comme le dossier de l'addon change à chaque version, le programme de veille est copié dans `%LOCALAPPDATA%\rustycursor\bin\`. La fenêtre met cette copie à jour à son ouverture. **[mon choix]**

Si l'addon a été supprimé de rustyfiles, le programme de veille retire son entrée `Run` et s'arrête. Les packs restent en place, pour ne pas casser le curseur actif.

### Données

Tout est dans `%LOCALAPPDATA%\rustycursor\` : `packs\`, `bin\`, `backup.json`, `settings.json`, et une copie du dernier `packs.json` téléchargé.

Réseau : seulement `packs.json`, les aperçus et les `.zip` demandés. Aucune statistique, aucun compte.

## 6. Technique

- Rust, interface avec `gpui` et `gpui-component` depuis `gelenmedya/rf-gpui`, à la révision utilisée par rustyfiles. **[mon choix]**
- Deux crates : `cursor-core` (lecture des packs, installation, registre), sans interface, et `rustycursor` (fenêtre et `--watch`).
- Code sous licence MIT. Les packs gardent leur propre licence. **[décidé]**
- Rust n'est pas installé sur le PC de développement. Il faudra `rustup`, et vérifier que Visual Studio 2022 Community contient les outils C++.

## 7. Tests

- **Automatiques** : lecture des `.inf` des 6 familles, y compris les cas incomplets ; alias de noms ; archives piégées (`..`, taille excessive, SHA-256 faux) ; sauvegarde et restauration sur une clé de registre de test, jamais sur la vraie.
- **Manuels sur le PC** : appliquer chaque famille et le pack `W11_dark_v2.2` déjà présent, comparer les curseurs chargés aux fichiers, restaurer, puis basculer le thème.
- **Dans rustyfiles** : installer, ouvrir, mettre à jour et supprimer l'addon avec une liste de test.

La v1 est prête quand les 6 familles s'installent, s'appliquent et se restaurent correctement, et que l'addon passe ce parcours dans rustyfiles.

## 8. Publication

1. Créer le dépôt GitHub public, avec le code, `packs.json`, les aperçus et un README qui crédite les auteurs.
2. Publier une release avec `rustycursor-<version>-x64.zip`.
3. Proposer l'ajout à `addons.json` par une pull request. gelenmedya décide.

Chaque étape demande l'accord de l'utilisateur au moment de la faire. Avant le premier commit, il choisit le nom et l'adresse e-mail visibles dans l'historique public.
