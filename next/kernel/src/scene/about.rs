//! What each scene says about itself through the system button: a line or two in its panel,
//! and Aki's longer explanation, for those that have one. Each scene keeps its own beside
//! its code, as `ABOUT` and `EXPLAINED`. See "Teaching it, and help where you are" in
//! `docs/vision.md`.

use actions::device::ByDevice;

use super::{assembly, console_scene, levels_list, level, wifi_settings, worlds_menu, memory, menu, playground, reference_page, title, word_editor, Scene};

/// The same text for both devices, for help that names neither.
pub(super) const fn same(text: &'static [u8]) -> ByDevice<&'static [u8]> {
    ByDevice { controller: text, keyboard: text }
}

/// What Aki says while explaining: she's explaining, and has nothing more to add.
const EXPLAINING: ByDevice<&[u8]> = same(b"Aki, explaining.");

impl Scene {
    /// What this scene is for, in the system button's panel.
    pub(super) fn about(&self) -> ByDevice<&'static [u8]> {
        match self {
            Scene::Title(_) => title::ABOUT,
            Scene::Menu(_) => menu::ABOUT,
            Scene::Playground(_) => playground::ABOUT,
            Scene::Console(_) => console_scene::ABOUT,
            Scene::Programs(list) => list.about(),
            Scene::Words(_) => word_editor::ABOUT,
            Scene::Editor(_) => assembly::ABOUT,
            Scene::Reference(_) => reference_page::ABOUT,
            Scene::Memory(_) => memory::ABOUT,
            Scene::Worlds(_) => worlds_menu::ABOUT,
            Scene::Wifi(_) => wifi_settings::ABOUT,
            Scene::Levels(_) => levels_list::ABOUT,
            Scene::Level(_) => level::ABOUT,
            Scene::Explain(_) => EXPLAINING,
        }
    }

    /// Aki's explanation of this scene, if it has one.
    pub(super) fn explained(&self) -> Option<&'static [u8]> {
        match self {
            Scene::Playground(_) => Some(playground::EXPLAINED),
            Scene::Editor(_) => Some(assembly::EXPLAINED),
            Scene::Worlds(_) | Scene::Levels(_) | Scene::Level(_) => Some(levels_list::EXPLAINED),
            Scene::Title(_) | Scene::Menu(_) | Scene::Console(_) | Scene::Programs(_) | Scene::Words(_) | Scene::Reference(_) | Scene::Memory(_) | Scene::Explain(_) | Scene::Wifi(_) => None,
        }
    }
}
