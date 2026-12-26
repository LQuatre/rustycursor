# rustycursor

Des packs de curseurs pour Windows, en un clic : un addon pour [rustyfiles](https://github.com/gelenmedya/rustyfiles), qui marche aussi seul.
[In English](README.md)

- Une galerie de packs, chacun avec son auteur, sa licence et sa source.
- Installe et applique un pack sans droits administrateur.
- Importe tes propres packs depuis un `.zip` ou un dossier, et te laisse vérifier quel fichier sert à quoi.
- Remet tes curseurs d'avant, ou ceux de Windows.
- Suit le thème clair ou sombre de Windows avec un pack pour chacun, si tu l'actives.
- Prend l'apparence de ton rustyfiles : thème, couleurs, accent, police, taille du texte, langue et matériau des fenêtres, HyperGlass compris.

## Packs

| Pack | Auteur | Licence | Installation |
|---|---|---|---|
| [Bibata](https://github.com/ful1e5/Bibata_Cursor) | ful1e5 | GPL-3.0 | en un clic |
| [BreezeX](https://github.com/ful1e5/BreezeX_Cursor) | ful1e5 | GPL-3.0 | en un clic |
| [Google Cursor](https://github.com/ful1e5/Google_Cursor) | ful1e5 | GPL-3.0 | en un clic |
| [Fuchsia](https://github.com/ful1e5/fuchsia-cursor) | ful1e5 | GPL-3.0 | en un clic |
| [Nordzy](https://github.com/guillaumeboehm/Nordzy-cursors) | guillaumeboehm | GPL-3.0 | en un clic |
| [Windows 11 Cursors Concept](https://www.deviantart.com/jepricreations/art/Windows-11-Cursors-Concept-v2-886489356) | jepriCreations | non précisée | à télécharger sur la page de l'auteur, puis à importer |
| [macOS](https://github.com/ful1e5/apple_cursor) | ful1e5 | GPL-3.0 | en un clic |

Les packs en un clic viennent directement des versions publiées par leurs auteurs sur GitHub. Leur SHA-256 est vérifié avant
l'extraction. Aucun fichier d'un pack n'est jamais exécuté.

**Pour proposer un pack**, ouvre une issue avec sa page et sa licence. Un pack en un clic doit avoir une licence qui autorise sa
redistribution. Les autres peuvent être listés avec un lien.

## Ce que ça change sur ton PC

- Les réglages de curseur de ton compte Windows (`HKCU\Control Panel\Cursors`). Tes curseurs d'avant sont gardés dans `backup.json`.
- `%LOCALAPPDATA%\rustycursor` : les packs installés et les réglages.
- Seulement si tu actives le suivi du thème : un petit programme lancé à l'ouverture de session.

Il ne va en ligne que pour la liste des packs, leurs images et les packs que tu installes.

**Avant de le supprimer**, utilise *Restaurer* pour retrouver tes curseurs d'avant. Les packs installés restent dans
`%LOCALAPPDATA%\rustycursor`, pour ne pas casser les curseurs utilisés. Supprime ce dossier une fois les tiens restaurés.

Limite connue : Windows peut garder son propre dessin pour les deux curseurs rares *lieu* et *personne*.

## Ligne de commande

- `--restore` remet tes curseurs d'avant ; `--follow-theme=on` ou `off` active ou arrête le suivi du thème. Les deux marchent sans
  fenêtre et finissent avec 0, ou 1 en cas d'échec.
- `--uninstall` fait les deux : il arrête le suivi et remet tes curseurs d'avant. rustyfiles le lance avant de supprimer l'addon.

## Compiler

Rust (MSVC) sous Windows : `cargo build --release -p rustycursor`. `cargo test --workspace` ne touche jamais à tes réglages de curseur.

## Licence

Le code est sous [licence MIT](LICENSE). Les packs, et leurs images dans [`previews`](previews/README.md), gardent la licence de leurs
auteurs. Les fichiers `.inf` utilisés par les tests appartiennent à [leurs projets](crates/cursor-core/tests/fixtures/README.md).
