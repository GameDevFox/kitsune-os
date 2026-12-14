use damage::{Damage, Rect};

const ROOM: usize = 4;

fn sorted(damage: &mut Damage<ROOM>) -> Vec<Rect> {
    let mut rects = damage.rects().to_vec();
    rects.sort_by_key(|rect| (rect.top, rect.left));
    rects
}

#[test]
fn nothing_drawn_is_no_damage() {
    let mut damage = Damage::<ROOM>::new();
    damage.add(Rect::new(10, 10, 0, 5));
    damage.add(Rect::new(10, 10, 5, 0));
    assert!(damage.rects().is_empty());
}

#[test]
fn rows_drawn_one_under_another_become_one_rect() {
    let mut damage = Damage::<ROOM>::new();
    for row in 0..30 {
        damage.add(Rect::new(100 + row % 3, 200 + row, 50, 1));
    }
    assert_eq!(damage.rects(), [Rect { left: 100, top: 200, right: 152, bottom: 230 }]);
}

#[test]
fn apart_areas_stay_apart() {
    let mut damage = Damage::<ROOM>::new();
    damage.add(Rect::new(0, 0, 10, 10));
    damage.add(Rect::new(100, 100, 10, 10));
    assert_eq!(sorted(&mut damage), [Rect::new(0, 0, 10, 10), Rect::new(100, 100, 10, 10)]);
}

#[test]
fn a_rect_inside_another_adds_nothing() {
    let mut damage = Damage::<ROOM>::new();
    damage.add(Rect::new(0, 0, 100, 100));
    damage.add(Rect::new(10, 10, 5, 5));
    assert_eq!(damage.rects(), [Rect::new(0, 0, 100, 100)]);
}

#[test]
fn one_that_bridges_two_takes_both_in() {
    let mut damage = Damage::<ROOM>::new();
    damage.add(Rect::new(0, 0, 10, 10));
    damage.add(Rect::new(20, 0, 10, 10));
    damage.add(Rect::new(5, 5, 20, 2));
    assert_eq!(damage.rects(), [Rect::new(0, 0, 30, 10)]);
}

#[test]
fn when_full_it_merges_where_least_is_added() {
    let mut damage = Damage::<ROOM>::new();
    for corner in [(0, 0), (500, 0), (0, 500), (500, 500)] {
        damage.add(Rect::new(corner.0, corner.1, 10, 10));
    }
    // Nearest the bottom right one.
    damage.add(Rect::new(520, 520, 10, 10));
    assert_eq!(sorted(&mut damage), [Rect::new(0, 0, 10, 10), Rect::new(500, 0, 10, 10), Rect::new(0, 500, 10, 10), Rect::new(500, 500, 30, 30)]);
}

#[test]
fn every_pixel_drawn_stays_covered_and_none_overlap() {
    let mut damage = Damage::<ROOM>::new();
    let drawn: Vec<Rect> = (0..40).map(|n| Rect::new((n * 37) % 300, (n * 53) % 200, 5 + n % 7, 3 + n % 5)).collect();
    for rect in &drawn {
        damage.add(*rect);
    }
    assert!(damage.rects().len() <= ROOM);
    let rects = damage.rects().to_vec();
    let covered = |x: usize, y: usize| rects.iter().any(|r| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y));
    for rect in &drawn {
        for y in rect.top..rect.bottom {
            for x in rect.left..rect.right {
                assert!(covered(x, y), "({x}, {y}) of {rect:?} lost");
            }
        }
    }
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            let overlap = a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
            assert!(!overlap, "{a:?} and {b:?} overlap");
        }
    }
}

#[test]
fn clearing_forgets_it_all() {
    let mut damage = Damage::<ROOM>::new();
    damage.add(Rect::new(0, 0, 10, 10));
    damage.clear();
    assert!(damage.rects().is_empty());
}

#[test]
fn a_box_made_when_full_takes_in_what_it_then_meets() {
    let mut damage = Damage::<ROOM>::new();
    for rect in [Rect::new(0, 0, 10, 10), Rect::new(12, 10, 10, 10), Rect::new(0, 500, 10, 10), Rect::new(500, 500, 10, 10)] {
        damage.add(rect);
    }
    // It meets neither of the first two, merges with the first, which costs least, and
    // their box then reaches the second.
    damage.add(Rect::new(20, 0, 5, 5));
    assert_eq!(sorted(&mut damage), [Rect::new(0, 0, 25, 20), Rect::new(0, 500, 10, 10), Rect::new(500, 500, 10, 10)]);
}

const SCREEN: (usize, usize) = (1920, 1080);

#[test]
fn an_area_on_the_screen_is_kept_whole() {
    assert_eq!(Rect::clipped(10, 20, 30, 40, SCREEN.0, SCREEN.1), Rect::new(10, 20, 30, 40));
}

#[test]
fn an_area_off_the_left_and_top_loses_what_is_off() {
    assert_eq!(Rect::clipped(-5, -8, 30, 40, SCREEN.0, SCREEN.1), Rect::new(0, 0, 25, 32));
}

#[test]
fn an_area_off_the_right_and_bottom_loses_what_is_off() {
    assert_eq!(Rect::clipped(1900, 1000, 100, 1600, SCREEN.0, SCREEN.1), Rect { left: 1900, top: 1000, right: 1920, bottom: 1080 });
}

#[test]
fn an_area_wholly_off_the_screen_is_empty() {
    assert!(Rect::clipped(1920, 0, 100, 100, SCREEN.0, SCREEN.1).is_empty());
    assert!(Rect::clipped(-200, 0, 100, 100, SCREEN.0, SCREEN.1).is_empty());
}
