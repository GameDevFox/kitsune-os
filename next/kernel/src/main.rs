#![no_std]
#![no_main]

#[macro_use]
mod console;

mod aki;
mod assets;
mod card;
mod checks;
mod clocks;
mod cube;
mod cursor;
mod den;
mod devices;
mod display;
mod net;
mod gic;
mod gpu_cube;
mod heartbeat;
mod image;
mod input;
mod interrupts;
mod integrity;
mod pcie;
mod usb;
mod pictures;
mod scene;
mod rainbow;
mod random;
mod router;
mod sound;
mod spin;
mod square;
mod taiga;
mod temperature;
mod text;
mod time;
mod trig;
mod upload;
mod video;
mod xhci;
mod watchdog;
mod wifi;

#[path = "arch/aarch64/mod.rs"]
mod arch;
#[path = "board/raspi4/mod.rs"]
mod board;

pub(crate) const SCREEN_WIDTH: u32 = 1920;
const SCREEN_HEIGHT: u32 = 1080;

const MICROSECONDS_PER_MILLISECOND: u32 = 1000;

#[no_mangle]
pub extern "C" fn kernel_main() -> ! {
    // The timer restarts at a reset, so on a real boot this is how long the firmware took.
    // After `cargo pi`, it's just how long the board has been up.
    let started = board::microseconds();
    arch::enable_mmu(&board::MEMORY_MAP, &den::user_memory());
    arch::prepare_user();
    board::console_init();
    println!("Hello, World!");
    println!("Kernel started {} ms after reset.", started / MICROSECONDS_PER_MILLISECOND);
    // First, so a change made while loading or booting is reported before anything else.
    integrity::start();

    devices::report();

    match board::raise_cpu_clock() {
        Some(megahertz) => println!("CPU clock set to {megahertz} MHz."),
        None => println!("Couldn't raise the CPU clock."),
    }

    // The drivers' checks wait for `Command::RunChecks`, to keep boots quick, apart from
    // PCIe's, which starts USB.
    interrupts::start();
    interrupts::start_tick();
    heartbeat::start();
    net::start();

    // This happens with nothing attached to the HDMI port, and shouldn't stop anything
    // that doesn't need a screen, such as updating the kernel over serial.
    let Some((framebuffer, hidden)) = board::framebuffer(SCREEN_WIDTH, SCREEN_HEIGHT) else {
        println!("The firmware gave no framebuffer, so carrying on without a screen.");
        card::report();
        pcie::check();
        report_ready(started);
        wifi::join_saved();
        scene::run_without_screen();
    };
    println!(
        "Framebuffer at {:#x}, {}x{}, {} bytes per row, {}.",
        framebuffer.base,
        framebuffer.width,
        framebuffer.height,
        framebuffer.pitch,
        if hidden.is_some() { "and another out of sight to flip to" } else { "with no room for another to flip to" }
    );
    framebuffer.fill(video::BLACK);
    display::keep(&framebuffer, hidden.as_ref());

    println!("Kitsune OS");
    card::report();
    taiga::start();
    // From TaigaFS, or the raw area until they've moved there.
    let in_taiga = taiga::card_block(taiga::IMAGES);
    let mut assets = assets::Assets::find(board::assets_region(), in_taiga.or_else(card::image_area));
    match assets.as_mut() {
        Some(images) => {
            let source = match (images.on_card(), in_taiga) {
                (true, Some(_)) => "in TaigaFS on the SD card",
                (true, None) => "in the SD card's raw area",
                (false, _) => "in memory",
            };
            println!("Images are {source}.");
            net::serve_page(images.get(assets::WEB));
        }
        None => println!("No images, in memory or on the SD card."),
    }
    println!("Press any button, on a controller or USB keyboard or typed here, to go on to the menu: Up and Down choose, Enter picks, Escape goes back. A terminal's arrow keys work too.");
    println!("The page's keys, which act on the Playground, going there first: 1 draws the original Aki, 2, 3, 4 her at x1, x2, x4. g puts her glasses on or off. 5 spins a cube, 6 with the GPU. 7 plays a tone, 8 a loaded clip, which she says. 9 prints the device tree over serial. 0 clears. c runs the checks.");
    // The Title screen's emblem and name, while what follows loads.
    scene::title::draw_splash(&framebuffer, &mut assets);
    // USB keyboards and mice, about 0.7 s, before anything is told the kernel is ready, so
    // nothing sends it commands while it can't read them.
    pcie::check();
    report_ready(started);
    // After Ready, to keep the boot quick: starting the chip takes about a second, and the
    // join then goes on in the main loop.
    wifi::join_saved();
    scene::run(&framebuffer, &mut assets, scene::Which::Title)
}

/// How long the kernel took to reach its main loop, from `started`, a reading of
/// `board::microseconds` on entry, to keep an eye on reload times. Then tells whatever
/// mirrors the kernel's state, such as the page's panel, that everything is at its defaults.
fn report_ready(started: u32) {
    let taken = board::microseconds().wrapping_sub(started) / MICROSECONDS_PER_MILLISECOND;
    println!("Ready {taken} ms after the kernel started.");
    let mut packet = [0; protocol::MAX_PACKET_BYTES];
    let length = protocol::Message::Booted.encode(&mut packet);
    console::send_packet(&packet[..length]);
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("{info}");
    arch::halt()
}
