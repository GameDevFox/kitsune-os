use hvs::{pixels, showing, Refused, CONTEXT_START, END, LIST_WORDS};

/// The firmware's list for the 1920x1080 framebuffer, read over JTAG on 2026-12-08.
const FIRMWARE: [u32; LIST_WORDS] = [0x4800_d807, 0, 0x4000_fff0, 0x0438_0780, 0x0abc_def0, 0xfdbf_5000, 0x0abc_def1, 0x1e00, END];
const SECOND_BUFFER: u32 = 0xfe3d_e000;

#[test]
fn the_copy_shows_the_other_pixels_and_starts_its_context_afresh() {
    let list = showing(&FIRMWARE, SECOND_BUFFER).unwrap();
    assert_eq!(list, [0x4800_d807, 0, 0x4000_fff0, 0x0438_0780, CONTEXT_START, SECOND_BUFFER, CONTEXT_START, 0x1e00, END]);
}

#[test]
fn a_list_without_a_valid_plane_is_refused() {
    let mut list = FIRMWARE;
    list[0] = 0x0800_d807;
    assert_eq!(showing(&list, SECOND_BUFFER), Err(Refused::NotAPlane));
}

#[test]
fn a_scaled_plane_is_refused() {
    // A scaled plane has a ninth word, so its size says so.
    let mut list = FIRMWARE;
    list[0] = 0x4900_d807;
    assert_eq!(showing(&list, SECOND_BUFFER), Err(Refused::NotOneUnscaledPlane));
}

#[test]
fn a_second_plane_is_refused() {
    let mut list = FIRMWARE;
    list[8] = 0x4800_d807;
    assert_eq!(showing(&list, SECOND_BUFFER), Err(Refused::NotOneUnscaledPlane));
}

#[test]
fn a_list_says_which_pixels_it_shows() {
    assert_eq!(pixels(&FIRMWARE), 0xfdbf_5000);
    assert_eq!(pixels(&showing(&FIRMWARE, SECOND_BUFFER).unwrap()), SECOND_BUFFER);
}
