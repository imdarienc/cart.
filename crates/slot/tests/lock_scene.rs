use slot::lock_scene::{End, LockScene, Outcome, Press, CLOSE_MS, DROP_MS, OPEN_MS, SLIDE_MS};

const BOTH: usize = 2;

fn opened() -> LockScene {
    LockScene::open(BOTH, Some(0), false, 0)
}

#[test]
fn a_chosen_cart_goes_down_and_the_pair_goes_in() {
    let mut l = opened();
    assert_eq!(l.press(Press::Choose, true, OPEN_MS), Outcome::Drop);
    assert_eq!(l.end(OPEN_MS + DROP_MS / 2), None);
    assert_eq!(l.end(OPEN_MS + 10 * DROP_MS), Some(End::Insert(Some(0))));
}

#[test]
fn one_chosen_while_the_lid_still_opens_drops_once_it_is_open() {
    let mut l = opened();
    assert_eq!(l.press(Press::Choose, true, OPEN_MS / 2), Outcome::Nothing);
    assert!(!l.drop_chosen(OPEN_MS - 1));
    assert!(l.drop_chosen(OPEN_MS));
    assert!(!l.drop_chosen(OPEN_MS + 1), "it dropped twice");
}

#[test]
fn the_carts_go_round_with_nothing_between_the_last_and_the_first() {
    let mut l = opened();
    for at in [Some(1), None, Some(0)] {
        l.press(Press::Right, true, OPEN_MS);
        assert_eq!(l.at(), at);
    }
    for at in [None, Some(1), Some(0)] {
        l.press(Press::Left, true, OPEN_MS);
        assert_eq!(l.at(), at);
    }
}

#[test]
fn moving_on_forgets_what_was_chosen() {
    let mut l = opened();
    l.press(Press::Choose, true, 0);
    l.press(Press::Right, true, 10);
    assert!(!l.drop_chosen(OPEN_MS + SLIDE_MS));
}

#[test]
fn choosing_nothing_shuts_the_lid_and_plays_the_cart_alone() {
    let mut l = opened();
    l.press(Press::Left, true, OPEN_MS);
    assert_eq!(l.press(Press::Choose, true, OPEN_MS), Outcome::Nothing);
    assert_eq!(l.end(OPEN_MS + CLOSE_MS + 20), Some(End::Insert(None)));
}

#[test]
fn back_shuts_the_lid_from_where_it_is() {
    let mut l = opened();
    let before = l.pose(OPEN_MS / 2).open;
    l.press(Press::Back, true, OPEN_MS / 2);
    assert!((l.pose(OPEN_MS / 2).open - before).abs() < 0.01);
    assert_eq!(l.end(OPEN_MS / 2 + CLOSE_MS), Some(End::Shelf));
}

#[test]
fn a_cart_with_no_chip_is_refused_and_stays_up() {
    let mut l = opened();
    assert_eq!(l.press(Press::Choose, false, OPEN_MS), Outcome::Refused);
    assert!(!l.drop_chosen(OPEN_MS * 2));
    assert_eq!(l.end(OPEN_MS * 10), None);
}

#[test]
fn an_ejected_pair_comes_apart_and_leaves_the_shelf() {
    let l = LockScene::pull(BOTH, 1, 0);
    assert_eq!(l.end(CLOSE_MS / 2), None);
    assert_eq!(l.end(CLOSE_MS * 4), Some(End::Shelf));
}
