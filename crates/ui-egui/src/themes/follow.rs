// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! Themes that change with the system (#1203): one for when it is light, one for when it is dark.
//!
//! What is in use is always one of two things, never both, so that nothing chosen is passed over
//! without a word:
//! - one theme or plain look, whatever the system says (`UiState::theme_file`, or a
//!   `UiState::theme` other than [`Appearance::System`]);
//! - the pair below, by the system's setting ([`following`]). Choosing a single one ends it.

use mailcraft_model::theme_file::ThemeFile;
use serde_json::{Value, json};

use super::{find, in_use};
use crate::theme::Appearance;
use crate::{MailApp, UiState};

/// What is shown on one side of the system's setting. In JSON a plain look is its code, and a
/// theme `{"theme": name}`: an owner's theme may well be called "Dark".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Pick {
    /// MailCraft's own Light or Dark, by the side.
    #[default]
    Plain,
    ClassicLight,
    Theme(String),
}

impl Pick {
    fn read(value: &Value, dark: bool) -> Option<Pick> {
        if let Some(name) = value.get("theme").and_then(Value::as_str) {
            return Some(Pick::Theme(name.to_string()));
        }
        match (Appearance::from_code(value.as_str()?)?, dark) {
            (Appearance::Light, false) | (Appearance::Dark, true) => Some(Pick::Plain),
            (Appearance::ClassicLight, false) => Some(Pick::ClassicLight),
            _ => None,
        }
    }

    pub(super) fn value(&self, dark: bool) -> Value {
        match self {
            Pick::Theme(name) => json!({"theme": name}),
            plain => plain.appearance(dark).code().into(),
        }
    }

    fn appearance(&self, dark: bool) -> Appearance {
        match self {
            _ if dark => Appearance::Dark,
            Pick::ClassicLight => Appearance::ClassicLight,
            _ => Appearance::Light,
        }
    }
}

/// The pair, as `ui.json` keeps it: anything that can't be read is the plain look.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pair {
    pub light: Pick,
    pub dark: Pick,
}

impl serde::Serialize for Pair {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        json!({"light": self.light.value(false), "dark": self.dark.value(true)}).serialize(s)
    }
}

impl<'de> serde::Deserialize<'de> for Pair {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Pair, D::Error> {
        let value = <Value as serde::Deserialize>::deserialize(d)?;
        let side = |key: &str, dark| value.get(key).and_then(|v| Pick::read(v, dark)).unwrap_or_default();
        Ok(Pair { light: side("light", false), dark: side("dark", true) })
    }
}

/// Whether the look changes with the system.
pub fn following(ui: &UiState) -> bool {
    ui.theme == Appearance::System && find(ui, &ui.theme_file).is_none()
}

/// What the pair has for a side: a theme that is gone, or that was replaced by one for the other
/// side, is the plain look.
pub(super) fn side(ui: &UiState, dark: bool) -> (Appearance, Option<&ThemeFile>) {
    let pick = if dark { &ui.follow.dark } else { &ui.follow.light };
    let theme = match pick {
        Pick::Theme(name) => find(ui, name).filter(|t| t.dark() == dark),
        _ => None,
    };
    (pick.appearance(dark), theme)
}

/// `ui.theme` with `value` `system`: follow the system, with the sides named. The others stay as
/// they were. A side that can't be shown refuses the whole.
pub(crate) fn start(app: &mut MailApp, p: &Value) -> Result<Value, String> {
    let mut pair = app.ui.follow.clone();
    for (key, dark) in [("light", false), ("dark", true)] {
        let Some(value) = p.get(key) else { continue };
        let pick = Pick::read(value, dark)
            .ok_or_else(|| format!("`{key}` is {} or {{\"theme\": name}}", if dark { "dark" } else { "light, classicLight" }))?;
        let pick = match pick {
            Pick::Theme(name) => {
                let theme = find(&app.ui, &name).ok_or_else(|| tl!("There is no theme with that name.").to_string())?;
                if theme.dark() != dark {
                    return Err(format!("`{key}` is a theme whose base is {key}"));
                }
                Pick::Theme(theme.name().to_string())
            }
            plain => plain,
        };
        *(if dark { &mut pair.dark } else { &mut pair.light }) = pick;
    }
    app.ui.follow = pair;
    app.ui.theme = Appearance::System;
    app.ui.theme_file.clear();
    Ok(json!({"value": "system", "light": app.ui.follow.light.value(false), "dark": app.ui.follow.dark.value(true)}))
}

/// The tick box: begin with what is shown now on its own side, or stay with what is shown now.
pub(super) fn turn(app: &mut MailApp, on: bool) {
    let theme = in_use(&app.ui).map(|t| (t.name().to_string(), t.dark()));
    let (id, params) = match (on, theme) {
        (true, Some((name, dark))) => ("ui.theme", json!({"value": "system", (if dark { "dark" } else { "light" }): {"theme": name}})),
        (true, None) => match app.ui.theme {
            Appearance::Dark => ("ui.theme", json!({"value": "system", "dark": "dark"})),
            Appearance::System => ("ui.theme", json!({"value": "system"})),
            light => ("ui.theme", json!({"value": "system", "light": light.code()})),
        },
        (false, Some((name, _))) => ("ui.useTheme", json!({"name": name})),
        (false, None) => ("ui.theme", json!({"value": side(&app.ui, app.ui.system_dark).0.code()})),
    };
    let _ = app.run(id, params);
}

/// A theme the owner just made or brought in on the page, which shows it at once: when the look
/// was following the system it still is, with the theme on its own side.
pub(super) fn added(app: &mut MailApp, was_following: bool) {
    if !was_following {
        return;
    }
    let Some((name, dark)) = in_use(&app.ui).map(|t| (t.name().to_string(), t.dark())) else { return };
    let _ = app.run("ui.theme", json!({"value": "system", (if dark { "dark" } else { "light" }): {"theme": name}}));
    // (It may be for the other setting than the system has now: then nothing else shows it.)
    let text = if dark { tl!("{theme} is used when your system is dark.") } else { tl!("{theme} is used when your system is light.") };
    app.status(crate::i18n::fmt(text, &[("theme", &name)]));
}

/// A theme that is no more is on no side.
pub(super) fn removed(ui: &mut UiState, gone: &ThemeFile) {
    for pick in [&mut ui.follow.light, &mut ui.follow.dark] {
        if matches!(pick, Pick::Theme(name) if gone.is_named(name)) {
            *pick = Pick::Plain;
        }
    }
}

/// What is shown now, and why, under the themes.
pub(super) fn said(ui: &UiState) -> String {
    let dark = ui.system_dark;
    let theme = in_use(ui).map(|t| super::label(t.name()).to_string());
    let plain = if following(ui) { side(ui, dark).0 } else { ui.theme };
    let theme = theme.unwrap_or_else(|| tl!(plain.label()).to_string());
    let text = match (following(ui), dark) {
        (true, true) => tl!("Your system is dark now, so MailCraft uses {theme}."),
        (true, false) => tl!("Your system is light now, so MailCraft uses {theme}."),
        (false, _) => tl!("MailCraft always uses {theme}, whether your system is light or dark."),
    };
    crate::i18n::fmt(text, &[("theme", &theme)])
}
