# rustycursor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A rustyfiles add-on that installs, applies and restores Windows cursor packs from a credited gallery.

**Architecture:** `cursor-core` is a library with no UI: pack parsing, safe extraction, catalogue, download, registry. `rustycursor` is the program: a gpui window, plus a windowless `--watch` mode for light/dark switching. All registry code takes its key path as a parameter, so tests never touch the real cursor key.

**Tech Stack:** Rust 2024 edition (MSVC), `gpui-kit` 1.0.0 patched to `gelenmedya/rf-gpui` rev `bed09921868b3145c48d63e8dac113779e1fd807`, `windows` 0.62, `windows-registry` 0.6, `zip` 9.3, `ureq` ~3.5, `sha2` 0.10, `serde`/`serde_json` 1, `image` 0.25.

**Spec:** `docs/superpowers/specs/2026-12-22-rustycursor-design.md`

## Global Constraints

- `C:` has 1.9 GB free. Before any cargo or rustup command: `export RUSTUP_HOME=D:/dev/rustup CARGO_HOME=D:/dev/cargo CARGO_TARGET_DIR=D:/dev/target/rustycursor TEMP=D:/dev/tmp TMP=D:/dev/tmp PATH="/d/dev/cargo/bin:$PATH"`.
- Never execute a file from a pack. `.inf` files are read as text only.
- Never require administrator rights.
- Automated tests use `HKCU\Software\rustycursor-test\<unique>` and delete it afterwards. They never write to `HKCU\Control Panel\Cursors`.
- `backup.json` is written once and never overwritten.
- `CursorBaseSize` is never changed.
- `SystemParametersInfoW(SPI_SETCURSORS, 0, None, 0)`: the last argument is 0.
- Durable data lives in `%LOCALAPPDATA%\rustycursor\`, never in the add-on's folder.
- The release zip has `rustycursor.exe` at its top level.
- UI in French and English, following Windows, English by default.
- No repository, release or pull request is created online without the user's approval at that moment. No commit is made before the user picks the public name and e-mail.

## Review Focus

1. A pack's file was deleted or moved after installation: applying is refused and the registry stays as it was (Task 5).
2. The user's original key lacked some values: restoring removes the ones we added instead of leaving them (Task 5).
3. No connection at first launch: the gallery shows the built-in catalogue, not an empty page or an error (Task 4).
4. An imported pack has the same name as an installed one: both are kept, the second under a new id (Task 6).
5. The disk fills up during an install: a readable error, no half-installed pack, active cursors untouched (Task 6).

## File Structure

| File | Responsibility |
|---|---|
| `Cargo.toml` | workspace, pinned dependencies, rf-gpui patches |
| `crates/cursor-core/src/role.rs` | the 17 roles, registry names, file name aliases |
| `crates/cursor-core/src/inf.rs` | decode and parse `.inf` text |
| `crates/cursor-core/src/pack.rs` | find packs in a folder and map files to roles |
| `crates/cursor-core/src/archive.rs` | safe zip extraction |
| `crates/cursor-core/src/catalog.rs` | `packs.json` model and validation |
| `crates/cursor-core/src/download.rs` | HTTPS download with SHA-256 |
| `crates/cursor-core/src/registry.rs` | snapshot, apply, restore, schemes |
| `crates/cursor-core/src/library.rs` | installed packs on disk, `backup.json`, `settings.json` |
| `crates/rustycursor/src/main.rs` | argument handling, window or `--watch` |
| `crates/rustycursor/src/watch.rs` | theme watcher, `Run` entry |
| `crates/rustycursor/src/preview.rs` | cursor file to image |
| `crates/rustycursor/src/i18n.rs` | French and English strings |
| `crates/rustycursor/src/ui/{mod,gallery,import,settings}.rs` | window, cards, import screen, options |
| `packs.json`, `previews/*.png` | public catalogue |
| `tools/catalog.py` | computes sizes and hashes, checks the catalogue |

---

### Task 1: Toolchain, workspace and roles

**Files:** Create `Cargo.toml`, `.gitignore`, `LICENSE` (MIT), `crates/cursor-core/{Cargo.toml,src/lib.rs,src/role.rs}`

**Interfaces:**
- Produces: `enum Role` (derives `Copy, Eq, Ord, Hash, Serialize, Deserialize`), `Role::ALL: [Role; 17]` in Windows scheme order, `Role::reg_name(self) -> &'static str`, `Role::from_reg_name(&str) -> Option<Role>`, `Role::from_file_name(&str) -> Option<Role>`

- [ ] **Step 1:** Create the `D:\dev` folders. Install rustup (`winget install Rustlang.Rustup` or `rustup-init.exe`) with the Global Constraints environment, profile `minimal`, plus `clippy` and `rustfmt`. Run `cargo --version` and `rustc -vV`. Expected: host `x86_64-pc-windows-msvc`.
- [ ] **Step 2:** Create the workspace with `cursor-core` only. gpui comes in Task 8.
- [ ] **Step 3: Write failing tests**

```rust
#[test] fn windows_order() {
    let names: Vec<_> = Role::ALL.iter().map(|r| r.reg_name()).collect();
    assert_eq!(names, ["Arrow","Help","AppStarting","Wait","Crosshair","IBeam","NWPen","No",
        "SizeNS","SizeWE","SizeNWSE","SizeNESW","SizeAll","UpArrow","Hand","Pin","Person"]);
}
#[test] fn registry_names() {
    assert_eq!(Role::from_reg_name("crosshair"), Some(Role::Crosshair));
    for n in ["precisionhair", "Grab", "Pan", "Grabbing", "zoom-in"] { assert_eq!(Role::from_reg_name(n), None); }
}
#[test] fn file_names_seen_in_real_packs() {
    for (f, r) in [("Dng1.cur", Role::SizeNWSE), ("Diagonal_2.cur", Role::SizeNESW),
        ("diagonal-resize-1.cur", Role::SizeNWSE), ("Unavailiable.cur", Role::No),
        ("normal-select.cur", Role::Arrow), ("Default.cur", Role::Arrow), ("Work.ani", Role::AppStarting),
        ("working-in-background.ani", Role::AppStarting), ("beam.cur", Role::IBeam), ("Text.cur", Role::IBeam),
        ("precision.cur", Role::Crosshair), ("alt-select.cur", Role::UpArrow), ("Link.cur", Role::Hand)] {
        assert_eq!(Role::from_file_name(f), Some(r), "{f}");
    }
    assert_eq!(Role::from_file_name("Zoom-in.cur"), None);
}
```

- [ ] **Step 4:** Run `cargo test -p cursor-core`. Expected: compile failure, `Role` missing.
- [ ] **Step 5:** Implement. File names are compared lowercase, without extension or any non-alphanumeric character. Aliases:

| Role | Aliases |
|---|---|
| Arrow | pointer, default, normal, normalselect, arrow |
| Help | help, helpselect |
| AppStarting | work, working, workinginbackground, appstarting |
| Wait | busy, wait |
| Crosshair | cross, crosshair, precision, precisionselect |
| IBeam | text, ibeam, beam, textselect |
| NWPen | handwriting, nwpen, pen |
| No | unavailable, unavailiable, no |
| SizeNS | vert, vertical, verticalresize, ns |
| SizeWE | horz, horizontal, horizontalresize, ew |
| SizeNWSE | dgn1, dng1, diagonal1, diagonalresize1, nwse |
| SizeNESW | dgn2, dng2, diagonal2, diagonalresize2, nesw |
| SizeAll | move, sizeall |
| UpArrow | alternate, alt, altselect, alternateselect, uparrow, up |
| Hand | link, linkselect, hand |
| Pin | pin, location, locationselect |
| Person | person, personselect |

- [ ] **Step 6:** Run `cargo test -p cursor-core`. Expected: PASS.
- [ ] **Step 7:** Ask the user for the public commit name and e-mail (suggest GitHub's `noreply` address). `git init`, set them for this repository only, commit `feat: cursor roles`.

---

### Task 2: Read packs from a folder

**Files:** Create `crates/cursor-core/src/{inf.rs,pack.rs}`, `crates/cursor-core/tests/fixtures/*.inf` (the real `.inf` of each of the six families; add their source and GPL-3.0 licence in `fixtures/README.md`)

**Interfaces:**
- Consumes: `Role`
- Produces:
  - `inf::decode(&[u8]) -> String`
  - `inf::parse(&str) -> Inf`, `struct Inf { name: Option<String>, declared: BTreeMap<Role, String>, positional: Vec<String> }` (values are bare file names)
  - `pack::discover(&Path) -> io::Result<Vec<FoundPack>>`, `struct FoundPack { name: String, dir: PathBuf, files: BTreeMap<Role, PathBuf>, unmatched: Vec<PathBuf> }`
  - `pack::preferred(&[FoundPack]) -> Option<usize>`

- [ ] **Step 1: Write failing tests** (`.cur` files may be empty here: this layer only maps names)

```rust
#[test] fn incomplete_inf_is_completed_by_file_names() {   // breezex, macos, fuchsia
    // Build a folder from the fixture and the real file names.
    // declared has no No / SizeNWSE / SizeNESW
    assert!(!inf.declared.contains_key(&Role::No));
    // the result has them, from the file names, not from the wrong position
    assert_eq!(file(&p, Role::No), "Unavailiable.cur");
    assert_eq!(file(&p, Role::SizeNWSE), "Dng1.cur");
    assert_eq!(file(&p, Role::SizeNESW), "Dng2.cur");
    assert_eq!(file(&p, Role::SizeNS), "Vert.cur");
}
#[test] fn google_and_nordzy_have_fifteen_roles()  // no Pin, no Person, every other role present
#[test] fn declared_role_beats_file_name()          // inf says Arrow = "Link.cur": Arrow is Link.cur
#[test] fn folder_without_inf()                     // W11_dark_v2.2 file names: 17 roles
#[test] fn utf16_and_ansi_inf_decode()              // UTF-16LE with BOM, and Windows-1252 "é"
#[test] fn regular_size_is_preferred()              // "-Large-", "-Regular-", "-Small-": picks "-Regular-"
#[test] fn folder_without_arrow_is_not_a_pack()     // discover returns an empty list
```

- [ ] **Step 2:** Run `cargo test -p cursor-core pack inf`. Expected: FAIL.
- [ ] **Step 3:** Implement. Each folder that directly holds `.cur`/`.ani` files is one candidate. Role order: `declared`, then file name, then `positional`, the last only for an empty role and a file not used yet. File lookup ignores case. The pack name is `SCHEME_NAME`, or the folder name. A path inside an `.inf` is reduced to its file name.
- [ ] **Step 4:** Run the tests. Expected: PASS. Commit `feat: read cursor packs`.

---

### Task 3: Safe extraction

**Files:** Create `crates/cursor-core/src/archive.rs`

**Interfaces:**
- Produces: `archive::extract(zip: &Path, dest: &Path) -> Result<(), ArchiveError>`, `enum ArchiveError { UnsafePath(String), TooLarge, Io(io::Error), Invalid(String) }`, `const MAX_UNPACKED: u64 = 200 * 1024 * 1024`

- [ ] **Step 1: Write failing tests** (build the zips in the test)

```rust
#[test] fn only_cursor_files_come_out()   // .cur .ani .inf kept; .bat .exe .txt skipped
#[test] fn parent_and_absolute_paths_are_refused() // "../a.cur", "C:/a.cur", "/a.cur": UnsafePath, dest has no file
#[test] fn real_size_counts_not_the_header() // > MAX_UNPACKED while reading: TooLarge
#[test] fn accents_in_folder_names_survive() // "Thème/Flèche.cur"
```

- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement: check every name before writing anything, and count bytes while copying.
- [ ] **Step 4:** Run them. Expected: PASS. Commit `feat: safe pack extraction`.

---

### Task 4: Catalogue and download

**Files:** Create `packs.json`, `tools/catalog.py`, `crates/cursor-core/src/{catalog.rs,download.rs}`

**Interfaces:**
- Produces:
  - `struct Catalog { families: Vec<Family> }`, `struct Family { id, name, author, license, source: String, mode: Mode, variants: Vec<Variant> }`, `enum Mode { Download, Link }`, `struct Variant { id, name, url, sha256: String, size: u64, preview: Option<String> }`
  - `Catalog::parse(&[u8]) -> Result<Catalog, String>`, `Catalog::built_in() -> Catalog`
  - `catalog::load(url: &str, cache: &Path) -> (Catalog, Origin)`, `enum Origin { Online, Cache, BuiltIn }`
  - `download::fetch(url: &str, to: &Path, sha256: &str, size: u64, progress: &dyn Fn(u64)) -> Result<(), DownloadError>`, `enum DownloadError { Network(String), WrongFile, Io(io::Error) }`

- [ ] **Step 1:** Write `tools/catalog.py`: for each release in the spec, download the Windows zips to a folder on `D:`, compute size and SHA-256, write `packs.json`. With `--check`, compare instead of writing. Order: Bibata, BreezeX, Google Cursor, Fuchsia, Nordzy, Windows 11 Cursors Concept, macOS. The jepriCreations family has mode `link`, no variants, and the DeviantArt URL as source.
- [ ] **Step 2:** Run it. Expected: the six hashes listed in the spec match. If one differs, stop and report it.
- [ ] **Step 3: Write failing tests**

```rust
#[test] fn built_in_catalogue_is_valid() // 7 families, unique ids, https urls, 64 hex digits, link families have no variants
#[test] fn a_link_family_with_variants_is_refused()
#[test] fn unreachable_server_uses_cache_then_built_in() // http://127.0.0.1:9: Cache if the file exists, else BuiltIn
#[test] fn a_broken_cache_falls_back_to_built_in()
#[test] fn wrong_hash_leaves_no_file()   // local TcpListener server: WrongFile, target absent
#[test] fn more_bytes_than_announced_is_refused()
```

- [ ] **Step 4:** Implement. `packs.json` is embedded with `include_bytes!`. Connection timeout 10 s. Redirects stay HTTPS, except to `127.0.0.1` in tests.
- [ ] **Step 5:** Run the tests. Expected: PASS. Commit `feat: pack catalogue and download`.

---

### Task 5: Apply and restore

**Files:** Create `crates/cursor-core/src/registry.rs`

**Interfaces:**
- Consumes: `Role`
- Produces:
  - `struct CursorKey { path: String }`, `CursorKey::real()` (`Control Panel\Cursors`), `CursorKey::at(&str)`
  - `struct Snapshot { values: BTreeMap<String, RegValue> }` (serde; type and raw bytes of each value)
  - `CursorKey::snapshot(&self) -> Result<Snapshot, RegError>`
  - `CursorKey::apply(&self, name: &str, files: &BTreeMap<Role, PathBuf>) -> Result<(), RegError>`
  - `CursorKey::restore(&self, &Snapshot) -> Result<(), RegError>`
  - `CursorKey::windows_default(&self) -> Result<(), RegError>`
  - `CursorKey::schemes(&self) -> Vec<Scheme>`, `struct Scheme { name: String, files: BTreeMap<Role, PathBuf>, system: bool }` (HKCU, then HKLM)
  - `CursorKey::active_name(&self) -> Option<String>`
  - `registry::reload() -> Result<(), RegError>`, called by `apply`, `restore` and `windows_default` only for the real key

- [ ] **Step 1: Write failing tests**, each on its own test key

```rust
#[test] fn apply_writes_all_roles()  // REG_EXPAND_SZ, default value = name, "Scheme Source" = 1, scheme has 17 comma-separated entries
#[test] fn a_missing_role_is_empty() // no Pin: "" in the key, empty entry in the scheme
#[test] fn a_missing_file_changes_nothing() // MissingFile, snapshot before == after
#[test] fn restore_is_exact()        // types kept, values added by apply are gone, CursorBaseSize same
#[test] fn windows_default_uses_the_aero_scheme() // Arrow = %SystemRoot%\cursors\aero_arrow.cur
#[test] fn schemes_expand_variables() // %SystemRoot% expanded, empty entries skipped
```

- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement. `apply` checks files first, takes a snapshot, writes, and restores that snapshot if a write fails. `windows_default` reads the `Windows Aero` scheme from HKLM. The scheme entry goes to the `Schemes` subkey, and `restore` leaves other schemes alone.
- [ ] **Step 4:** Run them. Expected: PASS, and `reg query "HKCU\Control Panel\Cursors"` is identical before and after. Commit `feat: apply and restore cursors`.

---

### Task 6: Library of installed packs

**Files:** Create `crates/cursor-core/src/library.rs`, `crates/cursor-core/examples/try_pack.rs`

**Interfaces:**
- Consumes: everything above
- Produces:
  - `Library::open(root: PathBuf, key: CursorKey) -> io::Result<Library>`, `Library::default_root() -> PathBuf`
  - `struct Installed { id, name: String, files: BTreeMap<Role, PathBuf>, origin: Option<Credit> }`, `struct Credit { author, license, source: String }`
  - `Library::list(&self) -> Vec<Installed>`
  - `Library::install(&self, &Family, &Variant, progress: &dyn Fn(u64)) -> Result<Installed, LibError>`
  - `Library::inspect(&self, &Path) -> Result<Vec<FoundPack>, LibError>` (zip or folder), `Library::import(&self, &FoundPack) -> Result<Installed, LibError>`
  - `Library::apply(&self, id: &str)`, `Library::remove(&self, id: &str)`, `Library::restore_original(&self)`, each `-> Result<(), LibError>`
  - `Library::settings(&self) -> Settings`, `Library::save_settings(&self, &Settings) -> io::Result<()>`, `struct Settings { follow_theme: bool, light: Option<String>, dark: Option<String> }`

- [ ] **Step 1: Write failing tests** (temporary root, test key)

```rust
#[test] fn backup_is_written_once()           // apply A, apply B, restore_original: the state before A
#[test] fn failed_install_leaves_nothing()    // bad file, wrong hash: packs\ unchanged, no temporary folder
#[test] fn a_write_error_leaves_nothing()     // copying fails midway, as on a full disk: LibError::Io, same checks
#[test] fn same_name_twice_keeps_both()       // ids "test" and "test-2"
#[test] fn removing_the_active_pack_restores_first()
#[test] fn removing_an_id_with_a_path_is_refused() // "..", "a\\b"
#[test] fn unreadable_settings_fall_back_to_default() // follow_theme = false
```

- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement. Each installed folder holds a `pack.json` with the `Installed` data and relative file names. Every kept file must load with `LoadCursorFromFileW`. Installation works in `packs\.tmp-<id>` and ends with a rename. `backup.json` is created with `create_new`.
- [ ] **Step 4:** Run `cargo test -p cursor-core`. Expected: PASS.
- [ ] **Step 5:** Write `try_pack`: takes a zip, imports it into a temporary root, prints the role table. Run it on the six downloaded zips. Expected: 17 roles, or 15 for Google Cursor and Nordzy. Commit `feat: pack library`.

---

### Task 7: Real check of the engine

**Files:** Create `crates/cursor-core/examples/apply_real.rs`

- [ ] **Step 1:** Write the example: snapshot the real key to a file, apply a pack, compare each `LoadCursorW` image with its file, wait 5 s, restore.
- [ ] **Step 2:** Tell the user that the cursor will change for a few seconds, then run it for the six families and `W11_dark_v2.2`. Expected: 15 common roles match for each pack, and the final registry export equals the first one.
- [ ] **Step 3:** Look into `Pin` and `Person` still showing the Windows drawing. Write the finding in `docs/notes.md`. This does not block v1.
- [ ] **Step 4:** Commit `test: check packs on real cursors`.

---

### Task 8: Window and gallery

**Files:** Modify `Cargo.toml`. Create `crates/rustycursor/{Cargo.toml,build.rs,rustycursor.rc}`, `assets/rustycursor.ico`, `src/{main.rs,preview.rs,i18n.rs}`, `src/ui/{mod.rs,gallery.rs}`

**Interfaces:**
- Consumes: `Library`, `Catalog`
- Produces:
  - `gallery::cards(&Catalog, &[Installed], &[Scheme], active: Option<&str>) -> Vec<Card>`, `struct Card { title: String, credit: Option<Credit>, state: CardState }`, `enum CardState { Downloadable, Installed, Active, LinkOnly, System }`
  - `preview::render(&Path, size: u32) -> Option<image::RgbaImage>` (first frame of an `.ani`)
  - `i18n::Lang::{En, Fr}`, `i18n::Lang::from_locale(&str)`, `i18n::t(Lang, Key) -> &'static str`

- [ ] **Step 1:** Add `gpui-kit = "1.0.0"` and copy the full `[patch.crates-io]` list from rustyfiles' `Cargo.toml` at the pinned revision. Use `gelenmedya/hypertask`'s `src/main.rs` as the reference for opening a window. Build an empty window. Expected: `cargo build -p rustycursor` succeeds and the window opens.
- [ ] **Step 2: Write failing tests**

```rust
#[test] fn card_states()        // one card per state; the jepriCreations family is LinkOnly
#[test] fn order()              // installed first, then catalogue order, macOS last among downloads
#[test] fn every_card_has_its_credit() // author, licence, source for each catalogue family
#[test] fn preview_of_cur_and_ani()    // visible pixels for both
#[test] fn both_languages_have_every_key()
#[test] fn locale()             // "fr-CA": Fr, "de-DE": En
```

- [ ] **Step 3:** Implement the logic, then the cards: preview, name, author, licence, "Source" link, variant choice, button from the spec's table. Downloads run off the interface thread, with progress, and a second click on the same card is ignored. Errors appear on the card in plain words.
- [ ] **Step 4:** Add the "Restaurer" menu with its two choices: "Mes curseurs d'avant" and "Curseurs Windows par défaut".
- [ ] **Step 5:** Run the tests, then check by hand in light and dark: install, apply, restore, remove, offline start. Commit `feat: gallery window`.

---

### Task 9: Import screen

**Files:** Create `crates/rustycursor/src/ui/import.rs`

**Interfaces:**
- Consumes: `Library::inspect`, `Library::import`, `preview::render`
- Produces: `struct ImportModel { packs: Vec<FoundPack>, selected: Vec<bool> }`, `ImportModel::assign(&mut self, pack: usize, role: Role, file: Option<PathBuf>)`, `ImportModel::can_import(&self) -> bool`

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn assigning_moves_the_old_file_to_unmatched()
#[test] fn arrow_is_required()      // Arrow removed from a selected pack: can_import() == false
#[test] fn one_selected_pack_is_needed()
```

- [ ] **Step 2:** Implement the model, then the screen: file drop on the window, "Importer" button, one row per role with its image and a file choice, one check box per pack found. Unsupported files (`.rar`, `.7z`) give a message asking to extract them first and drop the folder.
- [ ] **Step 3:** Run the tests. By hand, import `C:\Windows\Cursors\W11_dark_v2.2` as a folder. Expected: 17 roles. Commit `feat: import packs`.

---

### Task 10: Light/dark switching

**Files:** Create `crates/rustycursor/src/{watch.rs,ui/settings.rs}`. Modify `src/main.rs`

**Interfaces:**
- Consumes: `Library`, `Settings`
- Produces: `watch::pack_for(&Settings, light: bool) -> Option<&str>`, `watch::run(&Library) -> !`, `watch::enable(&Library) -> io::Result<()>`, `watch::disable() -> io::Result<()>`, `watch::addon_present(addons_root: &Path) -> bool`

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn pack_follows_the_theme()   // light, dark, None when follow_theme is false or the pack is not chosen
#[test] fn addon_presence()           // installed.json present: true, absent: false
#[test] fn run_entry_points_to_bin()  // quoted path under rustycursor\bin, ends with --watch
```

- [ ] **Step 2:** Implement. `enable` copies the program to `bin\`, writes the `Run` value `rustycursor` and starts it. The window replaces an outdated copy when it opens, after stopping the watcher it started through a named event. A named mutex allows one watcher. The watcher waits on `RegNotifyChangeKeyValue` for `AppsUseLightTheme`, re-reads `settings.json` on each change, and exits after removing its `Run` value if `addon_present` is false.
- [ ] **Step 3:** Add the switch and the two pack lists to the window.
- [ ] **Step 4:** Run the tests. By hand: turn it on, change the Windows theme both ways, then turn it off. Expected: the cursor follows, about 0 % CPU while idle, no `Run` value and no process at the end. Commit `feat: follow the Windows theme`.

---

### Task 11: Previews, README and package

**Files:** Create `previews/*.png`, `previews/README.md`, `README.md`, `README.fr.md`, `tools/package.ps1`, `tools/test-addons.py`

- [ ] **Step 1:** Generate one preview per downloadable variant with `preview::render` (Arrow, Hand, IBeam, Wait, SizeAll, No on a transparent background). Fill in `preview` in `packs.json`. `previews/README.md` names each pack's author, source and licence.
- [ ] **Step 2:** Write both READMEs: what it does, the packs with author, licence and source, how to propose a pack, what stays on the PC after removal, how to restore cursors.
- [ ] **Step 3:** `package.ps1` builds in release and creates `rustycursor-0.1.0-x64.zip` with `rustycursor.exe`, `LICENSE` and `README.md` at the top level, then prints size and SHA-256.
- [ ] **Step 4:** `test-addons.py` takes the official `addons.json`, adds the local rustycursor entry (`by: "community"`, `experimental: true`), and serves the list and the zip on `127.0.0.1`.
- [ ] **Step 5:** Ask the user before restarting their rustyfiles with `RUSTYFILES_ADDONS_MANIFEST` set. Then test: install, open, update to a 0.1.1 test build, remove. Expected: each works, and the active cursor is intact after the update and the removal.
- [ ] **Step 6:** Commit `docs: readme, previews and packaging`.

---

### Task 12: Publication (each step needs the user's approval)

- [ ] **Step 1:** Create the public GitHub repository and push. Set the final repository URL in the `packs.json` address used by the program, then rebuild the package.
- [ ] **Step 2:** Publish release `v0.1.0` with the zip.
- [ ] **Step 3:** Open the pull request on `gelenmedya/rustyfiles` that adds the entry to `addons.json`, following its `.github/pull_request_template.md`.
