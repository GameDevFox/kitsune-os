use actions::device::{ByDevice, Device, LastUsed};

#[test]
fn instructions_are_for_a_controller_until_a_key_is_pressed() {
    let mut last = LastUsed::new();
    assert!(!last.catch_up());
    assert_eq!(last.shown(), Device::Controller);
    last.used(Device::Keyboard);
    assert_eq!(last.shown(), Device::Controller, "not partway through a frame");
    assert!(last.catch_up());
    assert_eq!(last.shown(), Device::Keyboard);
    assert!(!last.catch_up(), "it only changed once");
    last.used(Device::Keyboard);
    assert!(!last.catch_up());
    last.used(Device::Controller);
    assert!(last.catch_up());
    assert_eq!(last.shown(), Device::Controller);
}

#[test]
fn the_latest_of_several_in_a_frame_wins() {
    let mut last = LastUsed::new();
    last.used(Device::Keyboard);
    last.used(Device::Controller);
    assert!(!last.catch_up(), "nothing shown needs to change");
}

#[test]
fn each_device_gets_its_own() {
    let picks = ByDevice { controller: "A", keyboard: "Enter" };
    assert_eq!((picks.get(Device::Controller), picks.get(Device::Keyboard)), ("A", "Enter"));
}
