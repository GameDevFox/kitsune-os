use scenes::{Next, Stack, Which, STACK_DEPTH};

/// A stack after each of `steps`, and what the last of them shows.
fn after(steps: &[Next]) -> (Stack, Option<Which>) {
    let mut stack = Stack::new(Which::Title);
    let shown = steps.iter().fold(None, |_, &next| stack.follow(next));
    (stack, shown)
}

#[test]
fn the_title_screen_gives_way_to_the_menu_and_comes_back_once_nothing_is_open() {
    let (mut stack, shown) = after(&[Next::Replace(Which::Menu)]);
    assert_eq!((stack.open(), shown), (&[Which::Menu][..], Some(Which::Menu)));
    assert!(stack.can_leave());
    assert_eq!(stack.follow(Next::Pop), Some(Which::Title));
    assert_eq!(stack.open(), [Which::Title]);
}

#[test]
fn the_title_screen_alone_has_nowhere_to_go() {
    let (stack, shown) = after(&[Next::Pop]);
    assert_eq!((stack.open(), shown), (&[Which::Title][..], None));
    assert!(!stack.can_leave());
}

#[test]
fn leaving_a_pushed_scene_comes_back_to_the_one_below() {
    let (stack, shown) = after(&[Next::Replace(Which::Menu), Next::Push(Which::Programs), Next::Pop]);
    assert_eq!((stack.open(), shown), (&[Which::Menu][..], Some(Which::Menu)));
}

#[test]
fn leaving_a_replacement_skips_the_one_it_replaced() {
    let (mut stack, shown) = after(&[Next::Replace(Which::Menu), Next::Push(Which::Programs), Next::Replace(Which::Console)]);
    assert_eq!((stack.open(), shown), (&[Which::Menu, Which::Console][..], Some(Which::Console)));
    assert_eq!(stack.follow(Next::Pop), Some(Which::Menu));
}

#[test]
fn nothing_is_open_twice_running() {
    // Asked for again, it's shown afresh, as the checks are to run them again.
    let (stack, shown) = after(&[Next::Push(Which::Checks), Next::Push(Which::Checks)]);
    assert_eq!((stack.open(), shown), (&[Which::Title, Which::Checks][..], Some(Which::Checks)));
    let (stack, shown) = after(&[Next::Replace(Which::Menu), Next::Push(Which::Console), Next::Replace(Which::Menu)]);
    assert_eq!((stack.open(), shown), (&[Which::Menu][..], Some(Which::Menu)));
}

#[test]
fn the_main_menu_closes_everything_else() {
    let (stack, shown) = after(&[Next::Push(Which::Programs), Next::Push(Which::Console), Next::MainMenu]);
    assert_eq!((stack.open(), shown), (&[Which::Menu][..], Some(Which::Menu)));
    let (stack, shown) = after(&[Next::Replace(Which::Menu), Next::MainMenu]);
    assert_eq!((stack.open(), shown), (&[Which::Menu][..], None), "it's showing already");
}

#[test]
fn a_full_stack_forgets_the_oldest() {
    let mut stack = Stack::new(Which::Menu);
    for index in 1..STACK_DEPTH {
        stack.follow(Next::Push(if index % 2 == 0 { Which::Programs } else { Which::Console }));
    }
    assert_eq!((stack.open().len(), stack.open()[0]), (STACK_DEPTH, Which::Menu));
    assert_eq!(stack.follow(Next::Push(Which::Playground)), Some(Which::Playground));
    assert_eq!((stack.open().len(), stack.open()[0]), (STACK_DEPTH, Which::Console));
    assert_eq!(stack.follow(Next::Stay), None);
}
