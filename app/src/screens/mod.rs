//! Layar Settings sebagai class Screen Voyager.
use crate::navigation::{Screen, ScreenIdentity};

#[derive(Default)]
pub(crate) struct SettingsModel {
    pub(crate) section: &'static str,
}

#[derive(Clone, Copy)]
pub(crate) enum SettingsIntent {
    OpenSection(&'static str),
}

pub(crate) struct SettingsScreen;

impl Screen for SettingsScreen {
    type Model = SettingsModel;
    type Intent = SettingsIntent;
    fn identity() -> ScreenIdentity {
        ScreenIdentity {
            route: "settings",
            title: "Pengaturan",
            glyph: "⚙",
        }
    }
}

impl SettingsModel {
    pub(crate) fn update(&mut self, intent: SettingsIntent) {
        match intent {
            SettingsIntent::OpenSection(section) => self.section = section,
        }
    }
}
