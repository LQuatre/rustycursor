//! What the import screen edits: which packs to keep, and which file plays which role.

use std::path::PathBuf;

use cursor_core::pack::{self, FoundPack};
use cursor_core::role::Role;

pub struct ImportModel {
    pub packs: Vec<FoundPack>,
    pub selected: Vec<bool>,
}

impl ImportModel {
    pub fn new(packs: Vec<FoundPack>) -> ImportModel {
        let preferred = pack::preferred(&packs);
        ImportModel {
            selected: (0..packs.len()).map(|i| Some(i) == preferred).collect(),
            packs,
        }
    }

    /// Gives a role another file, or none. The file it had is free again unless another role uses it.
    pub fn assign(&mut self, pack: usize, role: Role, file: Option<PathBuf>) {
        let p = &mut self.packs[pack];
        let old = p.files.remove(&role);
        if let Some(f) = file {
            p.files.insert(role, f);
        }
        p.unmatched.extend(old);
        p.unmatched.retain(|f| !p.files.values().any(|used| used == f));
        p.unmatched.sort();
        p.unmatched.dedup();
    }

    /// Every cursor file of a pack.
    pub fn choices(&self, pack: usize) -> Vec<PathBuf> {
        let p = &self.packs[pack];
        let mut all: Vec<_> = p.files.values().chain(&p.unmatched).cloned().collect();
        all.sort();
        all.dedup();
        all
    }

    pub fn chosen(&self) -> impl Iterator<Item = &FoundPack> {
        self.packs
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(p, _)| p)
    }

    /// At least one pack is selected, and each selected one has an arrow.
    pub fn can_import(&self) -> bool {
        self.chosen().next().is_some() && self.chosen().all(|p| p.files.contains_key(&Role::Arrow))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> ImportModel {
        let pack = |name: &str| FoundPack {
            name: name.into(),
            dir: PathBuf::from(name),
            files: [(Role::Arrow, "a.cur".into()), (Role::Hand, "h.cur".into())].into(),
            unmatched: vec!["x.cur".into()],
        };
        ImportModel::new(vec![pack("Large"), pack("A-Regular-B")])
    }

    #[test]
    fn the_preferred_pack_is_selected_at_first() {
        assert_eq!(model().selected, [false, true]);
        assert!(model().can_import());
    }

    #[test]
    fn assigning_moves_the_old_file_to_unmatched() {
        let mut m = model();
        m.assign(1, Role::Hand, Some("x.cur".into()));
        assert_eq!(m.packs[1].files[&Role::Hand], PathBuf::from("x.cur"));
        assert_eq!(m.packs[1].unmatched, [PathBuf::from("h.cur")]);
        m.assign(1, Role::Hand, None);
        assert!(!m.packs[1].files.contains_key(&Role::Hand));
        assert_eq!(m.packs[1].unmatched, [PathBuf::from("h.cur"), PathBuf::from("x.cur")]);
    }

    #[test]
    fn a_file_can_play_two_roles() {
        let mut m = model();
        m.assign(1, Role::Hand, Some("a.cur".into()));
        assert_eq!(m.packs[1].files[&Role::Arrow], PathBuf::from("a.cur"));
        m.assign(1, Role::Hand, None);
        assert_eq!(m.packs[1].unmatched, [PathBuf::from("h.cur"), PathBuf::from("x.cur")]);
    }

    #[test]
    fn arrow_is_required() {
        let mut m = model();
        m.assign(0, Role::Arrow, None);
        assert!(m.can_import(), "the first pack is not selected");
        m.assign(1, Role::Arrow, None);
        assert!(!m.can_import());
    }

    #[test]
    fn one_selected_pack_is_needed() {
        let mut m = model();
        m.selected = vec![false, false];
        assert!(!m.can_import());
    }

    #[test]
    fn all_files_can_be_chosen_for_a_role() {
        assert_eq!(
            model().choices(1),
            [PathBuf::from("a.cur"), PathBuf::from("h.cur"), PathBuf::from("x.cur")]
        );
    }
}
