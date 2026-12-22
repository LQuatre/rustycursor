//! What the gallery shows: one card per family, imported pack and Windows scheme.

use std::collections::HashMap;

use cursor_core::catalog::{Catalog, Mode};
use cursor_core::library::{Credit, Installed};
use cursor_core::registry::Scheme;

/// The cursors in use.
#[derive(Clone, Debug, PartialEq)]
pub enum Active {
    Pack(String),
    Scheme(String),
    /// Cursors that are on no card.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardState {
    Downloadable,
    Installed,
    Active,
    LinkOnly,
    /// Listed by Windows: it can be applied, not removed.
    System,
}

/// What a card stands for, as places in the lists it was made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Family {
        family: usize,
        variant: usize,
        pack: Option<usize>,
    },
    Pack(usize),
    Scheme(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Tells it from every other card.
    pub key: String,
    pub title: String,
    pub credit: Option<Credit>,
    pub state: CardState,
    pub kind: Kind,
}

/// What is on this PC first, then the catalogue, then Windows' own. `chosen` holds the variant picked for a family's id.
pub fn cards(
    catalog: &Catalog,
    packs: &[Installed],
    schemes: &[Scheme],
    active: &Active,
    chosen: &HashMap<String, usize>,
) -> Vec<Card> {
    let is_active = |id: &str| matches!(active, Active::Pack(a) if a == id);
    let pack_state = |p: &Installed| {
        if is_active(&p.id) {
            CardState::Active
        } else {
            CardState::Installed
        }
    };
    let (mut here, mut listed, mut windows) = (Vec::new(), Vec::new(), Vec::new());

    for (family, f) in catalog.families.iter().enumerate() {
        let pack_of = |v: usize| packs.iter().position(|p| p.id == f.variants[v].id);
        let of_family = || 0..f.variants.len();
        let variant = (chosen.get(&f.id).copied().filter(|v| *v < f.variants.len()))
            .or_else(|| of_family().find(|v| is_active(&f.variants[*v].id)))
            .or_else(|| of_family().find(|v| pack_of(*v).is_some()))
            .unwrap_or(0);
        let pack = if f.variants.is_empty() { None } else { pack_of(variant) };
        let state = match (f.mode, pack) {
            (Mode::Link, _) => CardState::LinkOnly,
            (Mode::Download, Some(p)) => pack_state(&packs[p]),
            (Mode::Download, None) => CardState::Downloadable,
        };
        let credit = Credit {
            author: f.author.clone(),
            license: f.license.clone(),
            source: f.source.clone(),
        };
        let key = format!("family:{}", f.id);
        let card = Card {
            key,
            title: f.name.clone(),
            credit: Some(credit),
            state,
            kind: Kind::Family { family, variant, pack },
        };
        if of_family().any(|v| pack_of(v).is_some()) {
            here.push(card)
        } else {
            listed.push(card)
        }
    }
    let in_catalog = |id: &str| catalog.families.iter().flat_map(|f| &f.variants).any(|v| v.id == id);
    for (i, p) in packs.iter().enumerate().filter(|(_, p)| !in_catalog(&p.id)) {
        let key = format!("pack:{}", p.id);
        here.push(Card {
            key,
            title: p.name.clone(),
            credit: p.origin.clone(),
            state: pack_state(p),
            kind: Kind::Pack(i),
        });
    }
    for (i, s) in schemes.iter().enumerate() {
        let state = if *active == Active::Scheme(s.name.clone()) {
            CardState::Active
        } else {
            CardState::System
        };
        let key = format!("scheme:{}", s.name);
        let card = Card {
            key,
            title: s.name.clone(),
            credit: None,
            state,
            kind: Kind::Scheme(i),
        };
        if s.system { windows.push(card) } else { here.push(card) }
    }
    here.into_iter().chain(listed).chain(windows).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cursor_core::role::Role;
    use std::path::PathBuf;

    fn installed(id: &str, name: &str) -> Installed {
        Installed {
            id: id.into(),
            name: name.into(),
            files: [(Role::Arrow, PathBuf::from("a.cur"))].into(),
            origin: None,
        }
    }

    fn scheme(name: &str, system: bool) -> Scheme {
        Scheme {
            name: name.into(),
            files: [(Role::Arrow, PathBuf::from("b.cur"))].into(),
            system,
        }
    }

    fn all(packs: &[Installed], schemes: &[Scheme], active: Active) -> Vec<Card> {
        cards(&Catalog::built_in(), packs, schemes, &active, &HashMap::new())
    }

    fn state(cards: &[Card], title: &str) -> CardState {
        cards
            .iter()
            .find(|c| c.title == title)
            .unwrap_or_else(|| panic!("no card {title}"))
            .state
    }

    #[test]
    fn card_states() {
        let packs = [
            installed("bibata-modern-ice", "Bibata Modern Ice"),
            installed("imported-x", "X"),
        ];
        let schemes = [scheme("Mine", false), scheme("Windows Aero", true)];
        let c = all(&packs, &schemes, Active::Pack("imported-x".into()));
        assert_eq!(state(&c, "Bibata"), CardState::Installed);
        assert_eq!(state(&c, "X"), CardState::Active);
        assert_eq!(state(&c, "BreezeX"), CardState::Downloadable);
        assert_eq!(state(&c, "Windows 11 Cursors Concept"), CardState::LinkOnly);
        assert_eq!(state(&c, "Mine"), CardState::System);
        assert_eq!(state(&c, "Windows Aero"), CardState::System);
        let c = all(&packs, &schemes, Active::Scheme("Windows Aero".into()));
        assert_eq!(state(&c, "Windows Aero"), CardState::Active);
        assert_eq!(state(&c, "X"), CardState::Installed);
    }

    #[test]
    fn order() {
        let packs = [installed("imported-x", "X"), installed("nordzy-white", "Nordzy White")];
        let c = all(
            &packs,
            &[scheme("Mine", false), scheme("Windows Aero", true)],
            Active::Unknown,
        );
        let titles: Vec<_> = c.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Nordzy",
                "X",
                "Mine",
                "Bibata",
                "BreezeX",
                "Google Cursor",
                "Fuchsia",
                "Windows 11 Cursors Concept",
                "macOS",
                "Windows Aero"
            ]
        );
    }

    #[test]
    fn every_catalogue_card_has_its_credit() {
        let catalog = Catalog::built_in();
        let c = all(&[], &[], Active::Unknown);
        assert_eq!(c.len(), catalog.families.len());
        for f in &catalog.families {
            let credit = c.iter().find(|c| c.title == f.name).unwrap().credit.clone().unwrap();
            assert_eq!(
                (credit.author, credit.license, credit.source),
                (f.author.clone(), f.license.clone(), f.source.clone())
            );
        }
    }

    #[test]
    fn the_shown_variant_is_the_chosen_then_the_active_then_an_installed_one() {
        let packs = [
            installed("breezex-dark", "BreezeX Dark"),
            installed("breezex-light", "BreezeX Light"),
        ];
        let variant = |active: Active, chosen: &HashMap<String, usize>| {
            let c = cards(&Catalog::built_in(), &packs, &[], &active, chosen);
            let Kind::Family { variant, .. } = c[0].kind else {
                panic!()
            };
            (variant, c[0].state)
        };
        let none = HashMap::new();
        assert_eq!(variant(Active::Unknown, &none), (1, CardState::Installed));
        assert_eq!(
            variant(Active::Pack("breezex-light".into()), &none),
            (2, CardState::Active)
        );
        let chosen = HashMap::from([("breezex".to_owned(), 0)]);
        assert_eq!(
            variant(Active::Pack("breezex-light".into()), &chosen),
            (0, CardState::Downloadable)
        );
        // (a shorter list from the web must not leave a choice that points nowhere)
        let chosen = HashMap::from([("breezex".to_owned(), 99)]);
        assert_eq!(variant(Active::Unknown, &chosen), (1, CardState::Installed));
    }
}
