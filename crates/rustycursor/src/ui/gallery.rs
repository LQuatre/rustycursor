//! The page of cards.

use std::sync::atomic::Ordering;

use cursor_core::catalog::Origin;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{Main, Pictures, WINDOW};
use crate::cards::{self, Active, Card, CardState, Kind};
use crate::i18n::Key;
use crate::{pictures, watch};
use cursor_core::library::{LibError, Library};
use cursor_core::preview::{self, BUSY, COLUMNS, ROWS};

/// The size a cursor is shown at on a card.
const SHOWN: f32 = 56.;

impl Main {
    pub(super) fn gallery(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let cards = cards::cards(&self.catalog, &self.packs, &self.schemes, &self.active, &self.chosen);
        let cards: Vec<_> = cards.into_iter().map(|c| self.card(c, cx)).collect();
        v_flex()
            .flex_1()
            .min_h_0()
            .child(self.header(cx))
            .child(self.theme_strip(cx))
            .children(self.errors.get(WINDOW).map(|e| {
                div()
                    .px_4()
                    .pb_2()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(e.clone())
            }))
            .when(self.origin != Origin::Online, |el| {
                el.child(
                    div()
                        .px_4()
                        .pb_2()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(Key::Offline)),
                )
            })
            .child(
                div().flex_1().min_h_0().child(
                    div().size_full().overflow_y_scrollbar().child(
                        h_flex()
                            .flex_wrap()
                            .items_stretch()
                            .gap_3()
                            .px_4()
                            .pb_4()
                            .children(cards),
                    ),
                ),
            )
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let name = match &self.active {
            Active::Pack(id) => self.packs.iter().find(|p| p.id == *id).map(|p| p.name.clone()),
            Active::Scheme(name) => Some(name.clone()),
            Active::Unknown => self.lib.key().active_name(),
        };
        let name = name.unwrap_or_else(|| self.t(Key::OtherCursors).into());
        let (mine, windows, main) = (self.t(Key::RestoreMine), self.t(Key::RestoreWindows), cx.entity());
        h_flex()
            .flex_none()
            .justify_between()
            .p_4()
            .gap_3()
            .child(
                v_flex()
                    .min_w_0()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(Key::InUse)),
                    )
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).truncate().child(name)),
            )
            .child(
                h_flex().flex_none().gap_2().child(self.import_button(cx)).child(
                    Button::new("restore")
                        .outline()
                        .label(self.t(Key::Restore))
                        .dropdown_caret(true)
                        .disabled(self.busy.contains_key(WINDOW))
                        .dropdown_menu(move |menu, _, _| {
                            let (a, b) = (main.clone(), main.clone());
                            menu.item(PopupMenuItem::new(mine).on_click(move |_, _, cx| {
                                a.update(cx, |this, cx| this.restore(Library::restore_original, cx));
                            }))
                            .item(PopupMenuItem::new(windows).on_click(move |_, _, cx| {
                                b.update(cx, |this, cx| this.restore(Library::windows_default, cx));
                            }))
                        }),
                ),
            )
    }

    fn restore(&mut self, how: fn(&Library) -> Result<(), LibError>, cx: &mut Context<Self>) {
        self.run(WINDOW, cx, move |lib, _| {
            watch::give_up(lib)?;
            how(lib)
        });
    }

    fn import_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (zip, folder, main) = (self.t(Key::ImportZip), self.t(Key::ImportFolder), cx.entity());
        Button::new("import")
            .outline()
            .label(self.t(Key::Import))
            .tooltip(self.t(Key::DropHere))
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                let (a, b) = (main.clone(), main.clone());
                menu.item(PopupMenuItem::new(zip).on_click(move |_, _, cx| {
                    a.update(cx, |this, cx| this.pick_import(false, cx));
                }))
                .item(PopupMenuItem::new(folder).on_click(move |_, _, cx| {
                    b.update(cx, |this, cx| this.pick_import(true, cx));
                }))
            })
    }

    fn card(&mut self, card: Card, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let picture = match card.kind {
            Kind::Family { pack: Some(p), .. } | Kind::Pack(p) => {
                let pack = self.packs[p].clone();
                self.picture(format!("pack:{}", pack.id), || preview::draw(&pack.files))
            }
            Kind::Scheme(s) => {
                let scheme = self.schemes[s].clone();
                self.picture(format!("scheme:{}", scheme.name), || preview::draw(&scheme.files))
            }
            Kind::Family {
                family,
                variant,
                pack: None,
            } => {
                let id = self.catalog.families[family]
                    .variants
                    .get(variant)
                    .map(|v| v.id.clone());
                id.and_then(|id| match pictures::built_in(&id) {
                    Some(bytes) => self.picture(format!("listed:{id}"), || pictures::decode(bytes)),
                    None => self.from_web.get(&id).cloned(),
                })
            }
        };
        let muted = cx.theme().muted_foreground;
        let active = card.state == CardState::Active;
        let credit = match &card.credit {
            Some(c) => {
                let licence = if c.license.is_empty() {
                    self.t(Key::NoLicence)
                } else {
                    c.license.as_str()
                };
                format!("{} {} · {licence}", self.t(Key::By), c.author)
            }
            None if matches!(card.kind, Kind::Pack(_)) => self.t(Key::Imported).into(),
            None => self.t(Key::OfWindows).into(),
        };
        let source = card.credit.as_ref().map(|c| c.source.clone());
        let id = |what: &str| SharedString::from(format!("{what}:{}", card.key));
        v_flex()
            .id(id("card"))
            .on_hover(cx.listener({
                let (key, picture) = (card.key.clone(), picture.clone());
                move |this, over: &bool, window, _| this.hover(&key, *over, picture.as_deref(), window)
            }))
            .w(px(256.))
            // (a longer text makes the whole row higher)
            .min_h(px(280.))
            .p_3()
            .gap_2()
            .rounded_lg()
            .border_1()
            .border_color(if active { cx.theme().primary } else { cx.theme().border })
            .child(
                h_flex()
                    .h(px(SHOWN * ROWS as f32 + 16.))
                    .flex_none()
                    .justify_center()
                    .rounded_md()
                    .bg(cx.theme().muted)
                    .children(picture.as_ref().map(|p| self.moving(&card.key, p))),
            )
            .child(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(card.title.clone()),
                    )
                    .children(self.variants(&card, cx)),
            )
            .child(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .text_color(muted)
                    .child(div().min_w_0().truncate().child(credit))
                    .children(source.map(|url| {
                        Button::new(id("source"))
                            .link()
                            .xsmall()
                            .label(self.t(Key::Source))
                            .on_click(move |_, _, cx| cx.open_url(&url))
                    })),
            )
            .child(match self.errors.get(&card.key) {
                Some(e) => div().text_xs().text_color(cx.theme().danger).child(e.clone()),
                None if card.state == CardState::LinkOnly => {
                    div().text_xs().text_color(muted).child(self.t(Key::LinkHint))
                }
                None => div(),
            })
            .child(div().flex_1())
            .child(self.actions(&card, cx))
    }

    /// A pack's cursors, with the busy one turning.
    fn moving(&self, card: &str, pictures: &Pictures) -> impl IntoElement + use<> {
        let still = self.calm && self.trial.as_deref() != Some(card);
        let step = if still { 0 } else { self.tick };
        let busy = (!pictures.busy.is_empty()).then(|| pictures.busy[step % pictures.busy.len()].clone());
        let place = |n: u32| px(n as f32 * SHOWN);
        div()
            .relative()
            .w(place(COLUMNS))
            .h(place(ROWS))
            .child(img(pictures.grid.clone()).size_full())
            .children(busy.map(|b| {
                img(b)
                    .absolute()
                    .left(place(BUSY % COLUMNS))
                    .top(place(BUSY / COLUMNS))
                    .size(px(SHOWN))
            }))
    }

    /// The choice of a family's variant.
    fn variants(&self, card: &Card, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let Kind::Family { family, variant, .. } = card.kind else {
            return None;
        };
        let family = &self.catalog.families[family];
        if family.variants.len() < 2 {
            return None;
        }
        let names: Vec<SharedString> = family.variants.iter().map(|v| v.name.clone().into()).collect();
        let (id, main) = (family.id.clone(), cx.entity());
        let button = Button::new(SharedString::from(format!("variant:{id}")))
            .ghost()
            .xsmall()
            .label(names[variant].clone());
        Some(button.dropdown_caret(true).dropdown_menu(move |menu, _, _| {
            names.iter().enumerate().fold(menu, |menu, (i, name)| {
                let (id, main) = (id.clone(), main.clone());
                menu.item(
                    PopupMenuItem::new(name.clone())
                        .checked(i == variant)
                        .on_click(move |_, _, cx| {
                            main.update(cx, |this, cx| {
                                this.chosen.insert(id.clone(), i);
                                cx.notify();
                            });
                        }),
                )
            })
        }))
    }

    fn actions(&self, card: &Card, cx: &mut Context<Self>) -> AnyElement {
        let place = card.key.clone();
        let id = |what: &str| SharedString::from(format!("{what}:{place}"));
        if let Some(arrived) = self.busy.get(&place) {
            let total = match card.kind {
                Kind::Family {
                    family,
                    variant,
                    pack: None,
                } => self.catalog.families[family].variants[variant].size,
                _ => 0,
            };
            let part = if total == 0 {
                100.
            } else {
                arrived.load(Ordering::Relaxed) as f32 / total as f32 * 100.
            };
            return v_flex()
                .gap_1()
                .child(div().text_xs().child(self.t(Key::Installing)))
                .child(Progress::new(id("progress")).value(part))
                .into_any_element();
        }
        let main_button = match (card.state, card.kind) {
            (CardState::Active, _) => Button::new(id("active")).label(self.t(Key::Active)).disabled(true),
            (CardState::LinkOnly, _) => {
                let url = card.credit.as_ref().map(|c| c.source.clone()).unwrap_or_default();
                Button::new(id("page"))
                    .outline()
                    .label(self.t(Key::OpenPage))
                    .on_click(move |_, _, cx| cx.open_url(&url))
            }
            (
                _,
                Kind::Family {
                    family,
                    variant,
                    pack: None,
                },
            ) => {
                let family = self.catalog.families[family].clone();
                let variant = family.variants[variant].clone();
                Button::new(id("install"))
                    .primary()
                    .label(self.t(Key::InstallAndApply))
                    .on_click(cx.listener({
                        let place = place.clone();
                        move |this, _, _, cx| this.install(&place, family.clone(), variant.clone(), cx)
                    }))
            }
            (_, Kind::Family { pack: Some(p), .. } | Kind::Pack(p)) => {
                let (place, pack) = (place.clone(), self.packs[p].id.clone());
                Button::new(id("apply"))
                    .primary()
                    .label(self.t(Key::Apply))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let pack = pack.clone();
                        this.run(&place, cx, move |lib, _| lib.apply(&pack));
                    }))
            }
            (_, Kind::Scheme(s)) => {
                let (place, scheme) = (place.clone(), self.schemes[s].clone());
                Button::new(id("apply"))
                    .outline()
                    .label(self.t(Key::Apply))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let scheme = scheme.clone();
                        this.run(&place, cx, move |lib, _| lib.apply_scheme(&scheme));
                    }))
            }
        };
        let more = match card.kind {
            Kind::Family { pack: Some(p), .. } | Kind::Pack(p) => {
                let (pack, label, main, place) = (
                    self.packs[p].id.clone(),
                    self.t(Key::Remove),
                    cx.entity(),
                    place.clone(),
                );
                Some(
                    Button::new(id("more"))
                        .ghost()
                        .small()
                        .label("···")
                        .accessibility_label(label)
                        .dropdown_menu(move |menu, _, _| {
                            let (pack, main, place) = (pack.clone(), main.clone(), place.clone());
                            menu.item(PopupMenuItem::new(label).danger().on_click(move |_, _, cx| {
                                let pack = pack.clone();
                                main.update(cx, |this, cx| this.run(&place, cx, move |lib, _| lib.remove(&pack)));
                            }))
                        }),
                )
            }
            _ => None,
        };
        h_flex()
            .gap_2()
            .child(div().flex_1().child(main_button.small().w_full()))
            .children(more)
            .into_any_element()
    }
}
