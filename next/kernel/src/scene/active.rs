//! The active scene, whichever it is, and handing each frame, command and change to it: the
//! one place every scene is listed.

use super::*;

/// The active scene. Only one is ever alive, in `run`'s frame, which never returns, so a
/// variant much bigger than the others wastes nothing that boxing it would save.
#[allow(clippy::large_enum_variant)]
pub(super) enum Scene {
    Title(Title),
    Menu(Menu),
    Playground(Playground),
    Console(Console),
    Programs(Programs),
    Editor(Assembly),
    Words(WordEditor),
    Reference(ReferencePage),
    Memory(MemoryViewer),
    Worlds(worlds_menu::WorldsMenu),
    Levels(LevelsList),
    Level(LevelScene),
    Explain(Explanation),
    Wifi(wifi_settings::WifiSettings),
}

impl Scene {
    /// Makes a scene and shows it, drawing all of it on `framebuffer`.
    pub(super) fn show(which: Which, framebuffer: &Framebuffer, assets: &mut Option<Assets>) -> Self {
        match which {
            Which::Title => Scene::Title(Title::show(framebuffer, assets)),
            Which::Menu => Scene::Menu(Menu::show(framebuffer, assets)),
            Which::Playground => Scene::Playground(Playground::show(framebuffer, assets)),
            Which::Console => Scene::Console(Console::show(framebuffer, false)),
            Which::Checks => Scene::Console(Console::show(framebuffer, true)),
            Which::Programs => Scene::Programs(Programs::show(framebuffer, Kind::Program)),
            Which::Documents => Scene::Programs(Programs::show(framebuffer, Kind::Document)),
            Which::Document(name) => Scene::Words(WordEditor::show(framebuffer, name)),
            Which::Editor(name) => Scene::Editor(Assembly::show(framebuffer, Source::file(name))),
            Which::Example(index) => Scene::Editor(Assembly::show(framebuffer, Source::example(index))),
            Which::Reference(mnemonic) => Scene::Reference(ReferencePage::show(framebuffer, mnemonic)),
            Which::Memory(config) => Scene::Memory(MemoryViewer::show(framebuffer, config, &[])),
            Which::Worlds => Scene::Worlds(worlds_menu::WorldsMenu::show(framebuffer)),
            Which::Levels => Scene::Levels(LevelsList::show(framebuffer)),
            Which::Level(place) => Scene::Level(LevelScene::show(framebuffer, assets, place)),
            Which::Explain(text) => Scene::Explain(Explanation::show(framebuffer, assets, text)),
            Which::Wifi => Scene::Wifi(wifi_settings::WifiSettings::show(framebuffer)),
            Which::Kernel => Scene::Memory(MemoryViewer::show(framebuffer, memory::kernel(), &memory::kernel_landmarks())),
        }
    }

    pub(super) fn frame(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, actions: &[Action]) -> Next {
        match self {
            Scene::Title(title) => title.frame(framebuffer),
            Scene::Menu(menu) => menu.frame(framebuffer, assets, actions),
            Scene::Playground(playground) => playground.frame(framebuffer, assets, actions),
            Scene::Console(console) => console.frame(actions),
            Scene::Programs(programs) => programs.frame(framebuffer, actions),
            Scene::Editor(assembly) => assembly.frame(framebuffer, actions),
            Scene::Words(words) => words.frame(framebuffer, actions),
            Scene::Reference(page) => page.frame(framebuffer, actions),
            Scene::Memory(viewer) => viewer.frame(framebuffer, actions),
            Scene::Worlds(menu) => menu.frame(framebuffer, actions),
            Scene::Levels(list) => list.frame(framebuffer, actions),
            Scene::Level(level) => level.frame(framebuffer, assets, actions),
            Scene::Explain(explanation) => explanation.frame(framebuffer, assets, actions),
            Scene::Wifi(settings) => settings.frame(framebuffer, actions),
        }
    }

    /// Hands the scene one of the page's commands. A scene that would rather another
    /// handled it asks to switch, and the command goes to the new scene.
    pub(super) fn command(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, command: Command) -> Next {
        match self {
            Scene::Title(title) => title.command(),
            Scene::Menu(menu) => menu.command(),
            Scene::Console(console) => console.command(),
            Scene::Programs(programs) => programs.command(),
            Scene::Editor(assembly) => assembly.command(),
            Scene::Reference(_) | Scene::Words(_) => Next::Push(Which::Playground),
            Scene::Memory(viewer) => viewer.command(),
            Scene::Worlds(menu) => menu.command(),
            Scene::Levels(list) => list.command(),
            Scene::Level(_) | Scene::Explain(_) | Scene::Wifi(_) => Next::Push(Which::Playground),
            Scene::Playground(playground) => {
                playground.command(framebuffer, assets, command);
                Next::Stay
            }
        }
    }

    /// Uses new images, from upload memory, returning whether they were images.
    pub(super) fn use_images(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, images: &[u8]) -> bool {
        match self {
            // They show from the next time the scene is shown.
            Scene::Title(_) | Scene::Menu(_) | Scene::Console(_) | Scene::Programs(_) | Scene::Editor(_) | Scene::Words(_) | Scene::Reference(_) | Scene::Memory(_) | Scene::Worlds(_) | Scene::Levels(_) | Scene::Level(_) | Scene::Explain(_) | Scene::Wifi(_) => crate::assets::use_new(assets, images),
            Scene::Playground(playground) => playground.use_images(framebuffer, assets, images),
        }
    }

    /// The codes it has on each trigger.
    pub(super) fn offers(&self) -> Offers {
        match self {
            Scene::Menu(_) => menu::OFFERS,
            Scene::Editor(assembly) => assembly.offers(),
            Scene::Programs(programs) => programs.offers(),
            Scene::Words(words) => words.offers(),
            Scene::Memory(viewer) => viewer.offers(),
            Scene::Playground(_) => playground::OFFERS,
            Scene::Level(level) => level.offers(),
            Scene::Worlds(menu) => menu.offers(),
            Scene::Levels(list) => list.offers(),
            Scene::Wifi(settings) => settings.offers(),
            _ => Offers::NONE,
        }
    }

    /// Changes the instructions showing to `input::device`'s, where the two differ.
    pub(super) fn change_device(&mut self, framebuffer: &Framebuffer) {
        match self {
            Scene::Title(_) | Scene::Playground(_) | Scene::Console(_) => {}
            Scene::Menu(menu) => menu.change_device(framebuffer),
            Scene::Programs(programs) => programs.draw(framebuffer),
            Scene::Words(words) => words.draw(framebuffer),
            Scene::Editor(assembly) => assembly.change_device(framebuffer),
            Scene::Reference(page) => page.draw_help(framebuffer),
            Scene::Memory(viewer) => viewer.change_device(framebuffer),
            Scene::Worlds(menu) => menu.draw(framebuffer),
            Scene::Levels(list) => list.draw(framebuffer),
            Scene::Level(level) => level.change_device(framebuffer),
            Scene::Explain(explanation) => explanation.change_device(framebuffer),
            Scene::Wifi(settings) => settings.draw(framebuffer),
        }
    }

    /// Gets ready for part of the scene to be covered, with no frames until `uncover`. The
    /// Levels list shows a legend of its icons then.
    pub(super) fn cover(&self, framebuffer: &Framebuffer) {
        match self {
            Scene::Console(console) => console.cover(),
            Scene::Levels(_) => levels_legend::draw(framebuffer),
            _ => {}
        }
    }

    /// Carries on after being covered, what was there having been put back, but for the
    /// Levels list's legend, which it draws over.
    pub(super) fn uncover(&self, framebuffer: &Framebuffer) {
        match self {
            Scene::Console(console) => console.uncover(framebuffer),
            Scene::Levels(list) => list.draw_all(framebuffer),
            _ => {}
        }
    }

    /// Hides this scene and shows `which` in its place.
    pub(super) fn switch(self, which: Which, framebuffer: &Framebuffer, assets: &mut Option<Assets>) -> Self {
        match self {
            Scene::Title(_) | Scene::Menu(_) | Scene::Programs(_) | Scene::Words(_) | Scene::Reference(_) | Scene::Memory(_) | Scene::Worlds(_) | Scene::Levels(_) | Scene::Explain(_) | Scene::Wifi(_) => {}
            Scene::Level(level) => level.hide(),
            Scene::Playground(playground) => playground.hide(framebuffer),
            Scene::Console(console) => console.hide(),
            Scene::Editor(assembly) => assembly.hide(),
        }
        Scene::show(which, framebuffer, assets)
    }
}
