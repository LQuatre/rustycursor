//! The strip under the header: switching with Windows' theme.

use cursor_core::library::Settings;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{Main, WINDOW};
use crate::i18n::Key;
use crate::watch;

impl Main {
    pub(super) fn theme_strip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let on = self.settings.follow_theme;
        h_flex()
            .flex_none()
            .flex_wrap()
            .gap_3()
            .px_4()
            .pb_3()
            .text_sm()
            .child(
                Switch::new("follow")
                    .checked(on)
                    .label(self.t(Key::FollowTheme))
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        let settings = Settings {
                            follow_theme: *on,
                            ..this.settings.clone()
                        };
                        this.change_settings(settings, cx);
                    })),
            )
            .when(on, |el| {
                el.child(self.theme_choice(true, cx))
                    .child(self.theme_choice(false, cx))
            })
            .when(on && self.packs.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(Key::NoPackYet)),
                )
            })
    }

    fn theme_choice(&self, light: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = if light {
            self.settings.light.clone()
        } else {
            self.settings.dark.clone()
        };
        let name = chosen
            .as_ref()
            .and_then(|id| self.packs.iter().find(|p| p.id == *id))
            .map(|p| p.name.clone());
        let label = self.t(if light { Key::PackForLight } else { Key::PackForDark });
        let text = format!("{label} : {}", name.unwrap_or_else(|| self.t(Key::NotChosen).into()));
        let packs: Vec<_> = self
            .packs
            .iter()
            .map(|p| (p.id.clone(), SharedString::from(p.name.clone())))
            .collect();
        let main = cx.entity();
        Button::new(if light { "light" } else { "dark" })
            .outline()
            .small()
            .label(text)
            .dropdown_caret(true)
            .disabled(packs.is_empty())
            .dropdown_menu(move |menu, _, _| {
                packs
                    .iter()
                    .fold(menu.scrollable(true).max_h(px(320.)), |menu, (id, name)| {
                        let (id, main) = (id.clone(), main.clone());
                        menu.item(
                            PopupMenuItem::new(name.clone())
                                .checked(chosen.as_ref() == Some(&id))
                                .on_click(move |_, _, cx| {
                                    main.update(cx, |this, cx| {
                                        let mut settings = this.settings.clone();
                                        *(if light { &mut settings.light } else { &mut settings.dark }) =
                                            Some(id.clone());
                                        this.change_settings(settings, cx);
                                    });
                                }),
                        )
                    })
            })
    }

    /// Saves the settings, starts or ends the watcher, and puts the current theme's pack in use.
    fn change_settings(&mut self, settings: Settings, cx: &mut Context<Self>) {
        let switched = settings.follow_theme != self.settings.follow_theme;
        self.run(WINDOW, cx, move |lib, _| {
            lib.save_settings(&settings)?;
            match (switched, settings.follow_theme) {
                (true, true) => watch::enable(lib)?,
                (true, false) => watch::disable()?,
                _ => {}
            }
            watch::apply_now(lib)
        });
    }
}
