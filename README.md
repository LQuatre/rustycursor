# rustycursor

Cursor packs for Windows, in one click: an add-on for [rustyfiles](https://github.com/gelenmedya/rustyfiles) that also runs on its own.
[En français](README.fr.md)

- A gallery of packs, each with its author, licence and source.
- Installs and applies a pack without administrator rights.
- Imports your own packs from a `.zip` or a folder, and lets you check which file is which cursor.
- Puts your earlier cursors back, or Windows' own.
- Follows Windows' light and dark theme with a pack for each, if you turn it on.
- Looks like your rustyfiles: its theme, colours, accent, font, text size, language and window material, HyperGlass included.

## Packs

| Pack | Author | Licence | How |
|---|---|---|---|
| [Bibata](https://github.com/ful1e5/Bibata_Cursor) | ful1e5 | GPL-3.0 | one click |
| [BreezeX](https://github.com/ful1e5/BreezeX_Cursor) | ful1e5 | GPL-3.0 | one click |
| [Google Cursor](https://github.com/ful1e5/Google_Cursor) | ful1e5 | GPL-3.0 | one click |
| [Fuchsia](https://github.com/ful1e5/fuchsia-cursor) | ful1e5 | GPL-3.0 | one click |
| [Nordzy](https://github.com/guillaumeboehm/Nordzy-cursors) | guillaumeboehm | GPL-3.0 | one click |
| [Windows 11 Cursors Concept](https://www.deviantart.com/jepricreations/art/Windows-11-Cursors-Concept-v2-886489356) | jepriCreations | not stated | download it from the author's page, then import it |
| [macOS](https://github.com/ful1e5/apple_cursor) | ful1e5 | GPL-3.0 | one click |

One-click packs come straight from their authors' GitHub releases and are checked against a SHA-256 before they are unpacked. Nothing
in a pack is ever run.

**To propose a pack**, open an issue with its page and its licence. One-click packs need a licence that allows passing them on;
others can be listed with a link.

## What it changes on your PC

- The cursor settings of your Windows account (`HKCU\Control Panel\Cursors`). Your cursors from before are kept in `backup.json`.
- `%LOCALAPPDATA%\rustycursor`: the installed packs and the settings.
- Only with the light/dark switching on: a small program that starts at sign-in.

It goes online only for the list of packs, their pictures and the packs you install.

**Before you remove it**, use *Restore* to get your earlier cursors back. Installed packs stay in `%LOCALAPPDATA%\rustycursor` so that
the cursors in use do not break; delete that folder once you have restored yours.

Known limit: Windows may keep its own drawing for the two rare *location* and *person* cursors.

## Command line

- `--restore` puts your earlier cursors back; `--follow-theme=on` or `off` turns the light/dark switching on or off. Both work without a
  window and end with 0, or 1 if they failed.
- `--uninstall` does both: it ends the switching and puts your earlier cursors back. rustyfiles runs it before it removes the add-on.

## Build

Rust (MSVC) on Windows: `cargo build --release -p rustycursor`. `cargo test --workspace` never touches your cursor settings.

## Licence

The code is under the [MIT licence](LICENSE). The packs, and their pictures in [`previews`](previews/README.md), keep their authors'
licences. The `.inf` files used by the tests belong to [their projects](crates/cursor-core/tests/fixtures/README.md).
