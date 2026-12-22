//! The import screen: the packs found in a zip or a folder, and the role of each file.

use std::path::PathBuf;

use cursor_core::render;
use cursor_core::role::Role;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{IMPORT, Main, WINDOW};
use crate::i18n::{self, Key};
use crate::import_model::ImportModel;
use cursor_core::preview::Picture;

impl Main {
    /// Asks for a zip or a folder, then shows what is in it.
    pub(super) fn pick_import(&mut self, folder: bool, cx: &mut Context<Self>) {
        let options = PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: None,
        };
        let picked = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.open_import(path, cx));
            }
        })
        .detach();
    }

    pub(super) fn open_import(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // (the files of the zip on the screen would go away under an import that runs)
        if self.busy.contains_key(IMPORT) {
            return;
        }
        let lib = self.lib.clone();
        let read = cx.background_spawn(async move { lib.inspect(&path) });
        cx.spawn(async move |this, cx| {
            let found = read.await;
            this.update(cx, |this, cx| {
                this.errors.clear();
                this.pictures.retain(|k, _| !k.starts_with("file:"));
                match found {
                    Ok(packs) => this.import = Some(ImportModel::new(packs)),
                    Err(e) => {
                        this.errors.insert(WINDOW.into(), i18n::error(this.lang, &e));
                    }
                }
                cx.notify();
            })
        })
        .detach();
    }

    pub(super) fn import_screen(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let count = self.import.as_ref().map_or(0, |m| m.packs.len());
        let packs: Vec<_> = (0..count).map(|i| self.found_pack(i, cx)).collect();
        let busy = self.busy.contains_key(IMPORT);
        let ready = !busy && self.import.as_ref().is_some_and(ImportModel::can_import);
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                h_flex()
                    .flex_none()
                    .justify_between()
                    .p_4()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t(Key::ImportTitle)),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("cancel")
                                    .outline()
                                    .label(self.t(Key::Cancel))
                                    .disabled(busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.import = None;
                                        this.errors.clear();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("import")
                                    .primary()
                                    .label(self.t(Key::Import))
                                    .disabled(!ready)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let Some(model) = &this.import else { return };
                                        let chosen: Vec<_> = model.chosen().cloned().collect();
                                        this.run(IMPORT, cx, move |lib, _| {
                                            chosen.iter().try_for_each(|p| lib.import(p).map(drop))
                                        });
                                    })),
                            ),
                    ),
            )
            .children(self.errors.get(IMPORT).map(|e| {
                div()
                    .px_4()
                    .pb_2()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(e.clone())
            }))
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .size_full()
                        .overflow_y_scrollbar()
                        .child(v_flex().gap_3().px_4().pb_4().children(packs)),
                ),
            )
    }

    fn found_pack(&mut self, pack: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let model = self.import.as_ref().expect("the import screen is shown");
        let (name, selected, choices) = (
            model.packs[pack].name.clone(),
            model.selected[pack],
            model.choices(pack),
        );
        let no_arrow = selected && !model.packs[pack].files.contains_key(&Role::Arrow);
        let rows: Vec<_> = if selected {
            Role::ALL.map(|r| self.role_row(pack, r, &choices, cx)).into()
        } else {
            Vec::new()
        };
        v_flex()
            .gap_2()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                Checkbox::new(("pack", pack))
                    .label(name)
                    .checked(selected)
                    .on_change(cx.listener(move |this, on: &bool, _, cx| {
                        if let Some(m) = &mut this.import {
                            m.selected[pack] = *on;
                        }
                        cx.notify();
                    })),
            )
            .when(no_arrow, |el| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(self.t(Key::NeedsArrow)),
                )
            })
            .child(h_flex().flex_wrap().gap_2().children(rows))
    }

    fn role_row(
        &mut self,
        pack: usize,
        role: Role,
        choices: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let file = self
            .import
            .as_ref()
            .and_then(|m| m.packs[pack].files.get(&role).cloned());
        let picture = file.clone().and_then(|f| {
            self.picture(format!("file:{}", f.display()), || {
                render::render_file(&f, 64).map(|rgba| Picture {
                    width: 64,
                    height: 64,
                    rgba,
                })
            })
        });
        let name = |f: &PathBuf| SharedString::from(f.file_name().unwrap_or_default().to_string_lossy().into_owned());
        let none = SharedString::from(self.t(Key::NoFile));
        let items: Vec<(Option<PathBuf>, SharedString)> = std::iter::once((None, none.clone()))
            .chain(choices.iter().map(|f| (Some(f.clone()), name(f))))
            .collect();
        let (label, main) = (file.as_ref().map(name).unwrap_or(none), cx.entity());
        h_flex()
            .w(px(256.))
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .size(px(36.))
                    .p(px(2.))
                    .rounded_md()
                    .bg(cx.theme().muted)
                    .children(picture.map(|p| img(p).size(px(32.)))),
            )
            .child(
                v_flex()
                    .min_w_0()
                    .items_start()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(i18n::role(self.lang, role)),
                    )
                    .child(
                        Button::new(SharedString::from(format!("role:{pack}:{}", role.reg_name())))
                            .ghost()
                            .xsmall()
                            .label(label)
                            .dropdown_caret(true)
                            .dropdown_menu(move |menu, _, _| {
                                items
                                    .iter()
                                    .fold(menu.scrollable(true).max_h(px(320.)), |menu, (choice, text)| {
                                        let (main, choice) = (main.clone(), choice.clone());
                                        menu.item(PopupMenuItem::new(text.clone()).checked(choice == file).on_click(
                                            move |_, _, cx| {
                                                main.update(cx, |this, cx| {
                                                    if let Some(m) = &mut this.import {
                                                        m.assign(pack, role, choice.clone());
                                                    }
                                                    cx.notify();
                                                });
                                            },
                                        ))
                                    })
                            }),
                    ),
            )
    }
}
