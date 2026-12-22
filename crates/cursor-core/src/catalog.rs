//! The public list of packs, `packs.json`.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{archive, download};

const BUILT_IN: &[u8] = include_bytes!("../../../packs.json");
/// A list longer than this is not ours.
const MAX_LIST: u64 = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub families: Vec<Family>,
}

/// Packs of one author that share a design.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Family {
    pub id: String,
    pub name: String,
    pub author: String,
    /// Empty when the author states none.
    pub license: String,
    pub source: String,
    pub mode: Mode,
    pub variants: Vec<Variant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// The licence allows passing the files on: installed in one click.
    Download,
    /// Only a link to the author's page.
    Link,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub id: String,
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub preview: Option<String>,
}

/// Where the list in use came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Online,
    Cache,
    BuiltIn,
}

impl Catalog {
    pub fn parse(bytes: &[u8]) -> Result<Catalog, String> {
        let catalog: Catalog = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        catalog.check()?;
        Ok(catalog)
    }

    /// The list this version was built with.
    pub fn built_in() -> Catalog {
        Catalog::parse(BUILT_IN).expect("the built-in list is checked by a test")
    }

    fn check(&self) -> Result<(), String> {
        let mut seen = HashSet::new();
        let https = |url: &str| url.starts_with("https://");
        for f in &self.families {
            let ids = std::iter::once(&f.id).chain(f.variants.iter().map(|v| &v.id));
            for id in ids {
                // (an id becomes a folder's name)
                if id.is_empty()
                    || !id
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                {
                    return Err(format!("not a plain id: {id:?}"));
                }
                if !seen.insert(id) {
                    return Err(format!("{id} is listed twice"));
                }
            }
            if f.name.is_empty() || f.author.is_empty() || !https(&f.source) {
                return Err(format!("{}: name, author or source is missing", f.id));
            }
            match f.mode {
                Mode::Link if !f.variants.is_empty() => return Err(format!("{}: a link has no files", f.id)),
                Mode::Download if f.variants.is_empty() || f.license.is_empty() => {
                    return Err(format!("{}: files or licence missing", f.id));
                }
                _ => {}
            }
            for v in &f.variants {
                let sha = v.sha256.len() == 64 && v.sha256.bytes().all(|b| b.is_ascii_hexdigit());
                let preview = v.preview.as_deref().is_none_or(https);
                if v.name.is_empty()
                    || !https(&v.url)
                    || !sha
                    || !preview
                    || !(1..=archive::MAX_UNPACKED).contains(&v.size)
                {
                    return Err(format!("{}: the entry is not complete", v.id));
                }
            }
        }
        Ok(())
    }
}

/// The list at `url`; without it the last one that was read (kept in `cache`); without that the built-in one.
pub fn load(url: &str, cache: &Path) -> (Catalog, Origin) {
    if let Ok(bytes) = download::read(url, MAX_LIST)
        && let Ok(catalog) = Catalog::parse(&bytes)
    {
        // (a cache that cannot be written only matters the next time there is no connection)
        let _ = cache.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(cache, &bytes);
        return (catalog, Origin::Online);
    }
    match std::fs::read(cache).ok().and_then(|b| Catalog::parse(&b).ok()) {
        Some(catalog) => (catalog, Origin::Cache),
        None => (Catalog::built_in(), Origin::BuiltIn),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> String {
        String::from_utf8(BUILT_IN.to_vec()).unwrap()
    }

    #[test]
    fn built_in_catalogue_is_valid() {
        let c = Catalog::parse(BUILT_IN).unwrap();
        assert_eq!(c, Catalog::built_in());
        let ids: Vec<_> = c.families.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "bibata",
                "breezex",
                "google",
                "fuchsia",
                "nordzy",
                "windows-11-concept",
                "macos"
            ]
        );
        assert_eq!(c.families.iter().map(|f| f.variants.len()).sum::<usize>(), 29);
        let concept = &c.families[5];
        assert_eq!((concept.mode, concept.author.as_str()), (Mode::Link, "jepriCreations"));
    }

    #[test]
    fn a_link_family_with_variants_is_refused() {
        assert!(Catalog::parse(text().replacen("\"download\"", "\"link\"", 1).as_bytes()).is_err());
    }

    #[test]
    fn unsafe_entries_are_refused() {
        let sha = &Catalog::built_in().families[0].variants[0].sha256;
        for (from, to) in [
            (
                "https://github.com/ful1e5/Bibata_Cursor/releases",
                "http://github.com/x",
            ),
            (sha.as_str(), "abc"),
            ("\"bibata\"", "\"../bibata\""),
            ("\"breezex\"", "\"bibata\""),
            ("\"GPL-3.0\"", "\"\""),
        ] {
            assert!(text().contains(from), "{from}");
            assert!(
                Catalog::parse(text().replacen(from, to, 1).as_bytes()).is_err(),
                "{from}"
            );
        }
    }

    #[test]
    fn unreachable_server_uses_cache_then_built_in() {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("packs.json");
        let nowhere = "http://127.0.0.1:9/packs.json";
        assert_eq!(load(nowhere, &cache), (Catalog::built_in(), Origin::BuiltIn));
        let changed = text().replacen("\"Bibata\"", "\"Kept\"", 1);
        std::fs::write(&cache, &changed).unwrap();
        let (c, origin) = load(nowhere, &cache);
        assert_eq!((c.families[0].name.as_str(), origin), ("Kept", Origin::Cache));
    }

    #[test]
    fn a_broken_cache_falls_back_to_built_in() {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("packs.json");
        std::fs::write(&cache, "{").unwrap();
        assert_eq!(load("http://127.0.0.1:9/", &cache).1, Origin::BuiltIn);
    }

    #[test]
    fn an_online_list_is_kept_for_later() {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("sub").join("packs.json");
        let url = crate::download::tests::serve(BUILT_IN.to_vec());
        assert_eq!(load(&url, &cache).1, Origin::Online);
        assert_eq!(std::fs::read(&cache).unwrap(), BUILT_IN);
    }
}
