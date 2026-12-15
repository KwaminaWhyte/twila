use twila_ui_proto::{Op, Prop};

use super::*;

fn create(id: u32, kind: &str) -> Op {
    Op::Create {
        id,
        kind: kind.into(),
    }
}

fn set(id: u32, name: &str, value: Prop) -> Op {
    Op::Set {
        id,
        name: name.into(),
        value,
    }
}

fn insert(parent: u32, index: u32, child: u32) -> Op {
    Op::Insert {
        parent,
        index,
        child,
    }
}

/// Counts what the host is asked to measure.
struct Counting(usize);

impl Measure for Counting {
    fn text(&mut self, text: &str, font: f32, max: Option<f32>) -> (f32, f32) {
        self.0 += 1;
        Approx.text(text, font, max)
    }
}

/// Column(padding: 16, gap: 8) { Text("Hello"); Row { Text("Total"); Spacer(); Text("GHS 5") } }
fn screen() -> Vec<Op> {
    vec![
        create(1, "Column"),
        set(1, "padding", Prop::Num(16.0)),
        set(1, "gap", Prop::Num(8.0)),
        create(2, "Text"),
        set(2, "value", Prop::Str("Hello".into())),
        create(3, "Row"),
        create(4, "Text"),
        set(4, "value", Prop::Str("Total".into())),
        create(5, "Spacer"),
        create(6, "Text"),
        set(6, "value", Prop::Str("GHS 5".into())),
        insert(3, 0, 4),
        insert(3, 1, 5),
        insert(3, 2, 6),
        insert(1, 0, 2),
        insert(1, 1, 3),
        Op::Root { id: 1 },
    ]
}

#[test]
fn columns_rows_and_spacers() {
    let mut l = Layout::new(390.0, 844.0);
    l.apply(&screen());
    l.compute(&mut Approx);
    let f = |id| l.frame(id).unwrap();
    // The root fills the screen.
    assert_eq!(
        f(1),
        Frame {
            x: 0.0,
            y: 0.0,
            width: 390.0,
            height: 844.0
        }
    );
    // Padding, then text, gap, the row.
    assert_eq!((f(2).x, f(2).y), (16.0, 16.0));
    assert_eq!(f(3).y, 16.0 + f(2).height + 8.0);
    assert_eq!(f(3).width, 390.0 - 32.0);
    // The spacer pushes the price to the right edge.
    let price = f(6);
    assert_eq!(price.x + price.width, 390.0 - 16.0);
    assert!(f(5).width > 200.0, "{:?}", f(5));
}

#[test]
fn text_wraps_to_the_width() {
    let mut l = Layout::new(120.0, 400.0);
    l.apply(&[
        create(1, "Column"),
        create(2, "Text"),
        set(
            2,
            "value",
            Prop::Str("Nothing yet. Add your first task above.".into()),
        ),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    let t = l.frame(2).unwrap();
    assert!(t.width <= 120.0, "{t:?}");
    assert!(t.height > 21.0 * 2.0, "wraps to several lines: {t:?}");
}

/// Text(long, padding: 16) across the screen: it wraps inside its padding,
/// not at the full width, so the view isn't cut to one line.
#[test]
fn padded_text_wraps_inside_its_padding() {
    let mut l = Layout::new(402.0, 800.0);
    l.apply(&[
        create(1, "Column"),
        create(2, "Text"),
        // About 387 points on one line: fits 402, not 402 - 32.
        set(
            2,
            "value",
            Prop::Str("Offline. Notes sync when you are back online".into()),
        ),
        set(2, "padding", Prop::Num(16.0)),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    let t = l.frame(2).unwrap();
    assert_eq!(t.width, 402.0);
    assert_eq!(
        t.height,
        21.0 * 2.0 + 32.0,
        "two lines and the padding: {t:?}"
    );
}

#[test]
fn changes_are_measured_once() {
    let mut l = Layout::default();
    let mut m = Counting(0);
    l.apply(&screen());
    l.compute(&mut m);
    let first = m.0;
    assert!(first >= 3);

    // Nothing changed: nothing is measured.
    l.compute(&mut m);
    assert_eq!(m.0, first);

    // One text changes: only it is measured, and the row moves the price.
    let before = l.frame(6).unwrap();
    l.apply(&[set(2, "value", Prop::Str("Hello again".into()))]);
    l.compute(&mut m);
    assert!(m.0 - first <= 2, "measured {} more", m.0 - first);
    assert_eq!(l.frame(6), Some(before));

    // A removed subtree is gone.
    l.apply(&[Op::Remove {
        parent: 1,
        child: 3,
    }]);
    l.compute(&mut m);
    assert_eq!(l.frame(6), None);
    assert_eq!(l.frame(3), None);
}

#[test]
fn buttons_and_fields_have_room_to_tap() {
    let mut l = Layout::default();
    l.apply(&[
        create(1, "Row"),
        set(1, "gap", Prop::Num(8.0)),
        set(1, "padding", Prop::Num(16.0)),
        create(2, "TextField"),
        set(2, "placeholder", Prop::Str("What needs doing?".into())),
        set(2, "grow", Prop::Num(1.0)),
        create(3, "Button"),
        set(3, "label", Prop::Str("Add".into())),
        insert(1, 0, 2),
        insert(1, 1, 3),
        create(4, "Column"),
        insert(4, 0, 1),
        Op::Root { id: 4 },
    ]);
    l.compute(&mut Approx);
    let field = l.frame(2).unwrap();
    let button = l.frame(3).unwrap();
    assert!(
        button.height >= 40.0 && field.height >= 40.0,
        "{field:?} {button:?}"
    );
    // The field takes what the button leaves.
    assert_eq!(field.x, 16.0);
    assert_eq!(button.x + button.width, 390.0 - 16.0);
    assert_eq!(field.x + field.width + 8.0, button.x);
}

/// A plain button is as wide as its words, so they line up with the edge;
/// a bordered one keeps room either side. Both stay tall enough to tap.
#[test]
fn a_plain_button_has_no_side_padding() {
    let mut l = Layout::default();
    let mut ops = vec![create(1, "Row"), create(9, "Column"), insert(9, 0, 1)];
    for (id, style) in [(2, None), (3, Some("plain"))] {
        ops.push(create(id, "Button"));
        ops.push(set(id, "label", Prop::Str("View all".into())));
        if let Some(s) = style {
            ops.push(set(id, "style", Prop::Token(s.into())));
        }
        ops.push(insert(1, id - 2, id));
    }
    ops.push(Op::Root { id: 9 });
    l.apply(&ops);
    l.compute(&mut Approx);
    let words = Approx.text("View all", 16.0, None).0;
    let (bordered, plain) = (l.frame(2).unwrap(), l.frame(3).unwrap());
    assert_eq!(bordered.width, words + 32.0);
    assert_eq!(plain.width, words);
    assert!(plain.height >= 40.0, "{plain:?}");
}

#[test]
fn frame_ops_only_for_what_moved() {
    let mut l = Layout::default();
    l.apply(&screen());
    l.compute(&mut Approx);
    let first = l.frame_ops();
    assert_eq!(first.len(), 6, "every node once: {first:#?}");
    assert!(l.frame_ops().is_empty());

    // Longer price text: the price and the spacer change, nothing else.
    l.apply(&[set(6, "value", Prop::Str("GHS 5,000.00".into()))]);
    l.compute(&mut Approx);
    let ids: Vec<u32> = l
        .frame_ops()
        .iter()
        .map(|op| match op {
            Op::Frame { id, .. } => *id,
            _ => 0,
        })
        .collect();
    assert_eq!(ids, vec![5, 6]);
}

#[test]
fn scroll_takes_its_space_and_content_overflows() {
    let mut l = Layout::new(300.0, 200.0);
    let mut ops = vec![
        create(1, "Column"),
        create(2, "Scroll"),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ];
    for i in 0..10 {
        ops.push(create(10 + i, "Text"));
        ops.push(set(10 + i, "value", Prop::Str(format!("line {i}"))));
        ops.push(insert(2, i, 10 + i));
    }
    l.apply(&ops);
    l.compute(&mut Approx);
    assert_eq!(l.frame(2).unwrap().height, 200.0);
    let last = l.frame(19).unwrap();
    assert!(
        last.y + last.height > 200.0,
        "content runs past the scroll: {last:?}"
    );
}

#[test]
fn a_sideways_scroll_is_as_tall_as_its_content() {
    let mut l = Layout::new(300.0, 600.0);
    let mut ops = vec![
        create(1, "Column"),
        create(2, "Scroll"),
        set(2, "axis", Prop::Token("horizontal".into())),
        create(3, "Text"),
        set(3, "value", Prop::Str("below".into())),
        insert(1, 0, 2),
        insert(1, 1, 3),
        Op::Root { id: 1 },
    ];
    for i in 0..3 {
        ops.push(create(10 + i, "Text"));
        ops.push(set(10 + i, "value", Prop::Str(format!("card {i}"))));
        ops.push(set(10 + i, "width", Prop::Num(250.0)));
        ops.push(set(10 + i, "height", Prop::Num(120.0)));
        ops.push(insert(2, i, 10 + i));
    }
    l.apply(&ops);
    l.compute(&mut Approx);
    let s = l.frame(2).unwrap();
    assert_eq!((s.width, s.height), (300.0, 120.0), "{s:?}");
    let last = l.frame(12).unwrap();
    assert_eq!(
        (last.x, last.width),
        (500.0, 250.0),
        "cards keep their width: {last:?}"
    );
    assert_eq!(l.frame(3).unwrap().y, 120.0, "what follows goes below");
}

/// Measures every text 150.4 wide.
struct Fractional;

impl Measure for Fractional {
    fn text(&mut self, _: &str, _: f32, _: Option<f32>) -> (f32, f32) {
        (150.4, 20.0)
    }
}

#[test]
fn text_keeps_its_measured_width() {
    let mut l = Layout::default();
    l.apply(&[
        create(1, "Column"),
        set(1, "align", Prop::Token("center".into())),
        create(2, "Text"),
        set(2, "value", Prop::Str("Paid. Receipt r-123".into())),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Fractional);
    assert!(l.frame(2).unwrap().width >= 150.4, "{:?}", l.frame(2));
}

#[test]
fn a_video_is_sixteen_by_nine_unless_given_a_height() {
    let frame = |height: Option<f64>| {
        let mut l = Layout::default();
        let mut ops = vec![
            create(1, "Column"),
            create(2, "Video"),
            insert(1, 0, 2),
            Op::Root { id: 1 },
        ];
        if let Some(h) = height {
            ops.insert(2, set(2, "height", Prop::Num(h)));
        }
        l.apply(&ops);
        l.compute(&mut Approx);
        l.frame(2).unwrap()
    };
    let f = frame(None);
    assert!((f.width / f.height - 16.0 / 9.0).abs() < 0.01, "{f:?}");
    assert_eq!(frame(Some(120.0)).height, 120.0);
}

#[test]
fn a_map_takes_the_space_left_unless_given_a_height() {
    let frame = |height: Option<f64>| {
        let mut l = Layout::new(390.0, 844.0);
        let mut ops = vec![
            create(1, "Column"),
            create(2, "Text"),
            set(2, "value", Prop::Str("Branches".into())),
            create(3, "Map"),
            insert(1, 0, 2),
            insert(1, 1, 3),
            Op::Root { id: 1 },
        ];
        if let Some(h) = height {
            ops.insert(4, set(3, "height", Prop::Num(h)));
        }
        l.apply(&ops);
        l.compute(&mut Approx);
        (l.frame(2).unwrap(), l.frame(3).unwrap())
    };
    let (text, map) = frame(None);
    assert!((text.height + map.height - 844.0).abs() < 0.5, "{map:?}");
    assert_eq!(frame(Some(160.0)).1.height, 160.0);
}

#[test]
fn a_web_view_fills_unless_given_a_size() {
    let frame = |props: &[(&str, f64)]| {
        let mut l = Layout::new(390.0, 844.0);
        let mut ops = vec![
            create(1, "Column"),
            create(2, "WebView"),
            insert(1, 0, 2),
            Op::Root { id: 1 },
        ];
        for (k, v) in props {
            ops.insert(2, set(2, k, Prop::Num(*v)));
        }
        l.apply(&ops);
        l.compute(&mut Approx);
        l.frame(2).unwrap()
    };
    assert_eq!(frame(&[]).height, 844.0);
    assert_eq!(frame(&[("height", 226.0)]).height, 226.0);
    let f = frame(&[("aspectRatio", 16.0 / 9.0)]);
    assert!((f.width / f.height - 16.0 / 9.0).abs() < 0.01, "{f:?}");
}

#[test]
fn a_lottie_is_square_unless_given_a_height() {
    let frame = |props: &[(&str, f64)]| {
        let mut l = Layout::default();
        let mut ops = vec![
            create(1, "Column"),
            create(2, "Lottie"),
            insert(1, 0, 2),
            Op::Root { id: 1 },
        ];
        for (k, v) in props {
            ops.insert(2, set(2, k, Prop::Num(*v)));
        }
        l.apply(&ops);
        l.compute(&mut Approx);
        l.frame(2).unwrap()
    };
    let f = frame(&[("width", 120.0)]);
    assert_eq!((f.width, f.height), (120.0, 120.0));
    let f = frame(&[("height", 80.0)]);
    assert_eq!(f.height, 80.0);
}

#[test]
fn a_date_picker_has_room_for_what_it_shows() {
    let width = |shows: Option<&str>| {
        let mut l = Layout::default();
        let mut ops = vec![
            create(1, "Row"),
            create(2, "DatePicker"),
            set(2, "label", Prop::Str("Wake up".into())),
            insert(1, 0, 2),
            Op::Root { id: 1 },
        ];
        if let Some(s) = shows {
            ops.insert(2, set(2, "shows", Prop::Token(s.into())));
        }
        l.apply(&ops);
        l.compute(&mut Approx);
        l.frame(2).unwrap().width
    };
    let (time, date, both) = (width(Some("time")), width(None), width(Some("dateAndTime")));
    assert!(time < date && date < both, "{time} {date} {both}");
}

#[test]
fn a_badge_is_as_wide_as_its_words() {
    let mut l = Layout::default();
    l.apply(&[
        create(1, "Column"),
        set(1, "width", Prop::Num(300.0)),
        create(2, "Badge"),
        set(2, "value", Prop::Str("New".into())),
        set(2, "fontSize", Prop::Num(12.0)),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    let badge = l.frame(2).unwrap();
    // The words and 8 points each side, not the column's 300.
    assert!(badge.width > 16.0 && badge.width < 100.0, "{badge:?}");
    assert!(badge.height > 6.0 + 12.0, "{badge:?}");
}

#[test]
fn a_banners_children_go_below_its_message() {
    let mut l = Layout::default();
    l.apply(&[
        create(1, "Column"),
        create(2, "Banner"),
        set(
            2,
            "message",
            Prop::Str("Payment failed: server error".into()),
        ),
        create(3, "Button"),
        set(3, "label", Prop::Str("Try again".into())),
        insert(2, 0, 3),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    let button = l.frame(3).unwrap();
    // Padding, a line of message, the gap.
    assert!(button.y >= 12.0 + 18.0 + 8.0, "{button:?}");
    let banner = l.frame(2).unwrap();
    assert!(
        banner.height >= button.y + button.height + 12.0 - banner.y,
        "{banner:?}"
    );
}

#[test]
fn grids_tabs_sheets_and_alerts() {
    let mut l = Layout::new(300.0, 600.0);
    l.apply(&[
        create(1, "Column"),
        // Grid(columns: 3) with four cells.
        create(2, "Grid"),
        set(2, "columns", Prop::Num(3.0)),
        create(10, "Text"),
        create(11, "Text"),
        create(12, "Text"),
        create(13, "Text"),
        set(10, "value", Prop::Str("a".into())),
        set(13, "value", Prop::Str("d".into())),
        insert(2, 0, 10),
        insert(2, 1, 11),
        insert(2, 2, 12),
        insert(2, 3, 13),
        insert(1, 0, 2),
        // An alert takes no room; a sheet isn't in the flow.
        create(3, "Alert"),
        insert(1, 1, 3),
        create(4, "Sheet"),
        create(40, "Button"),
        set(40, "label", Prop::Str("Close".into())),
        insert(4, 0, 40),
        insert(1, 2, 4),
        create(5, "Text"),
        set(5, "value", Prop::Str("after".into())),
        insert(1, 3, 5),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    let f = |id| l.frame(id).unwrap();
    assert_eq!(f(11).x, 100.0);
    assert_eq!(f(13).x, 0.0);
    assert!(f(13).y > f(10).y);
    assert_eq!(f(3).height, 0.0);
    // "after" follows the grid directly.
    assert_eq!(f(5).y, f(2).y + f(2).height);
    // The sheet has its own layout at the screen's width.
    assert_eq!(f(4).width, 300.0);
    assert!(f(40).height >= 40.0);
    // Its content keeps clear of the dialog's rounded edges.
    assert_eq!((f(40).x, f(40).y, f(40).width), (20.0, 24.0, 260.0));

    // Tabs: each tab fills the area above the bar.
    let mut l = Layout::new(300.0, 600.0);
    l.apply(&[
        create(1, "Tabs"),
        create(2, "Screen"),
        create(3, "Screen"),
        insert(1, 0, 2),
        insert(1, 1, 3),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    for id in [2, 3] {
        let t = l.frame(id).unwrap();
        assert_eq!(
            (t.y, t.width, t.height),
            (0.0, 300.0, 600.0 - TAB_BAR),
            "{t:?}"
        );
    }
}

/// A screen taller than its content fills exactly the space it's given,
/// directly in a tab or inside a component (`Tabs { HomeTab() }`): its
/// content scrolls inside it instead of running over the tab bar.
#[test]
fn a_long_screen_in_a_tab_stays_above_the_bar() {
    let mut l = Layout::new(300.0, 600.0);
    l.apply(&[
        create(1, "Tabs"),
        create(2, "Screen"),
        create(3, "Column"),
        set(3, "height", Prop::Num(2000.0)),
        insert(2, 0, 3),
        create(4, "HomeTab"),
        create(5, "Screen"),
        create(6, "Column"),
        set(6, "height", Prop::Num(2000.0)),
        insert(5, 0, 6),
        insert(4, 0, 5),
        insert(1, 0, 2),
        insert(1, 1, 4),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    for id in [2, 5] {
        let t = l.frame(id).unwrap();
        assert_eq!(
            (t.y, t.height),
            (0.0, 600.0 - TAB_BAR),
            "screen {id}: {t:?}"
        );
    }
    // The content keeps its height, for the screen to scroll.
    assert_eq!(l.frame(6).unwrap().height, 2000.0);

    // `Tab("Home") { HomeTab() }`: the content fills the tab.
    let mut l = Layout::new(300.0, 600.0);
    l.apply(&[
        create(1, "Tabs"),
        create(2, "Tab"),
        create(3, "HomeTab"),
        create(4, "Screen"),
        create(5, "Column"),
        set(5, "height", Prop::Num(2000.0)),
        insert(4, 0, 5),
        insert(3, 0, 4),
        insert(2, 0, 3),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    for id in [2, 3, 4] {
        let t = l.frame(id).unwrap();
        assert_eq!((t.y, t.height), (0.0, 600.0 - TAB_BAR), "node {id}: {t:?}");
    }

    // Under a bar that floats over it (iOS 26), the tab reaches the bottom,
    // or past it to the screen's edge.
    for (room, h) in [(0.0, 600.0), (-34.0, 634.0)] {
        l.set_tab_bar(room);
        l.compute(&mut Approx);
        for id in [2, 3, 4] {
            let t = l.frame(id).unwrap();
            assert_eq!((t.y, t.height), (0.0, h), "room {room}, node {id}: {t:?}");
        }
    }

    // A pushed screen inside a component (`depth`) fills the app too.
    let mut l = Layout::new(300.0, 600.0);
    l.apply(&[
        create(1, "App"),
        create(2, "Activity"),
        set(2, "depth", Prop::Num(1.0)),
        create(3, "Screen"),
        create(4, "Column"),
        set(4, "height", Prop::Num(2000.0)),
        insert(3, 0, 4),
        insert(2, 0, 3),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    for id in [2, 3] {
        assert_eq!(l.frame(id).unwrap().height, 600.0, "node {id}");
    }

    // A screen pushed on it (the stack stays mounted): each fills the app.
    l.apply(&[
        create(5, "Detail"),
        set(5, "depth", Prop::Num(2.0)),
        create(6, "Screen"),
        create(7, "Text"),
        insert(6, 0, 7),
        insert(5, 0, 6),
        insert(1, 1, 5),
    ]);
    l.compute(&mut Approx);
    for id in [2, 5, 6] {
        let f = l.frame(id).unwrap();
        assert_eq!((f.y, f.height), (0.0, 600.0), "node {id}");
    }

    // Pushed inside a tab (`Tabs(stacks: true)`): above the tab bar, or
    // down to the edge under a bar that floats over it.
    l.apply(&[set(5, "tab", Prop::Num(0.0))]);
    l.compute(&mut Approx);
    let f = l.frame(5).unwrap();
    assert_eq!((f.y, f.height), (0.0, 600.0 - TAB_BAR));
    l.set_tab_bar(-34.0);
    l.compute(&mut Approx);
    assert_eq!(l.frame(5).unwrap().height, 634.0);
    l.set_tab_bar(TAB_BAR);
    l.apply(&[Op::Unset {
        id: 5,
        name: "tab".into(),
    }]);
    l.compute(&mut Approx);
    assert_eq!(l.frame(5).unwrap().height, 600.0);

    // Shown as a modal it's a card a little below the top; as a sheet it
    // covers the lower part.
    l.apply(&[set(5, "presentation", Prop::Token("modal".into()))]);
    l.compute(&mut Approx);
    let f = l.frame(5).unwrap();
    assert_eq!((f.y, f.height), (MODAL_TOP, 600.0 - MODAL_TOP));
    // Its bar starts lower, clear of the card's corners, and its content
    // with it; content that runs under the bar stays at the top.
    assert_eq!(l.frame(7).unwrap().y, MODAL_TOP + 56.0 + CARD_BAR);
    l.apply(&[set(6, "bar", Prop::Token("transparent".into()))]);
    l.compute(&mut Approx);
    assert_eq!(l.frame(7).unwrap().y, MODAL_TOP);
    l.apply(&[Op::Unset {
        id: 6,
        name: "bar".into(),
    }]);
    l.apply(&[set(5, "presentation", Prop::Token("sheet".into()))]);
    l.compute(&mut Approx);
    let f = l.frame(5).unwrap();
    assert_eq!((f.y.round(), f.height.round()), (270.0, 330.0));
    assert_eq!(
        l.frame(6).unwrap().height.round(),
        330.0,
        "its Screen fills it"
    );
}

#[test]
fn a_new_root_frees_the_old_tree_and_its_sheets() {
    let mut l = Layout::new(300.0, 600.0);
    let tree = |base: u32| {
        vec![
            create(base, "Column"),
            create(base + 1, "Sheet"),
            create(base + 2, "Text"),
            set(base + 2, "value", Prop::Str("in the sheet".into())),
            insert(base + 1, 0, base + 2),
            insert(base, 0, base + 1),
            Op::Root { id: base },
        ]
    };
    l.apply(&tree(1));
    l.compute(&mut Approx);
    assert!(l.frame(2).is_some());
    l.apply(&tree(10));
    l.compute(&mut Approx);
    for gone in [1, 2, 3] {
        assert!(l.frame(gone).is_none(), "node {gone} outlived its tree");
    }
    // The new tree's sheet, inserted before its root op, is laid out.
    assert_eq!(l.frame(11).unwrap().width, 300.0);
    assert!(l.frame(12).unwrap().height > 0.0);
}

/// Row { Column { Text(long) }; Spacer() }: the text wraps at the screen's
/// width instead of running past it (a chat bubble).
#[test]
fn long_text_in_a_row_wraps() {
    let long = "Did you see the new designs? The colours are much better now, ".repeat(3);
    let ops = vec![
        create(1, "Row"),
        create(2, "Column"),
        set(2, "padding", Prop::Num(8.0)),
        create(3, "Text"),
        set(3, "value", Prop::Str(long)),
        create(4, "Spacer"),
        insert(2, 0, 3),
        insert(1, 0, 2),
        insert(1, 1, 4),
        Op::Root { id: 1 },
    ];
    let mut l = Layout::new(390.0, 844.0);
    l.apply(&ops);
    l.compute(&mut Approx);
    let bubble = l.frame(2).unwrap();
    let text = l.frame(3).unwrap();
    assert!(bubble.width <= 390.0, "{bubble:?}");
    assert!(text.width <= 390.0 - 16.0, "{text:?}");
    assert!(text.height > 40.0, "it wraps onto more lines: {text:?}");
}

#[test]
fn stack_children_share_a_cell_and_place_themselves() {
    let mut l = Layout::new(390.0, 844.0);
    l.apply(&[
        create(1, "Column"),
        create(2, "Stack"),
        create(3, "Column"),
        set(3, "height", Prop::Num(120.0)),
        create(4, "Text"),
        set(4, "value", Prop::Str("3".into())),
        set(4, "place", Prop::Token("topTrailing".into())),
        create(5, "Text"),
        set(5, "value", Prop::Str("Corner".into())),
        set(5, "place", Prop::Token("bottomLeading".into())),
        create(6, "Button"),
        set(6, "label", Prop::Str("Pay".into())),
        set(6, "place", Prop::Token("trailing".into())),
        insert(2, 0, 3),
        insert(2, 1, 4),
        insert(2, 2, 5),
        insert(1, 0, 2),
        insert(1, 1, 6),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    let f = |id| l.frame(id).unwrap();
    assert_eq!(f(2).height, 120.0, "one cell, not three rows");
    assert_eq!((f(4).x + f(4).width, f(4).y), (390.0, 0.0));
    assert_eq!((f(5).x, f(5).y + f(5).height), (0.0, 120.0));
    assert_eq!(f(6).x + f(6).width, 390.0, "trailing in a column");
}

#[test]
fn a_child_bigger_than_its_stack_is_centred_over_it() {
    let mut l = Layout::new(390.0, 844.0);
    l.apply(&[
        create(1, "Column"),
        create(2, "Stack"),
        set(2, "width", Prop::Num(300.0)),
        set(2, "height", Prop::Num(100.0)),
        create(3, "Image"),
        set(3, "width", Prop::Num(100.0)),
        set(3, "height", Prop::Num(300.0)),
        set(3, "place", Prop::Token("center".into())),
        insert(2, 0, 3),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    let f = l.frame(3).unwrap();
    assert_eq!((f.x, f.y, f.width, f.height), (100.0, -100.0, 100.0, 300.0));
}

#[test]
fn wrap_aspect_limits_and_lines() {
    let mut l = Layout::new(390.0, 844.0);
    let mut ops = vec![
        create(1, "Column"),
        create(2, "Row"),
        set(2, "wrap", Prop::Bool(true)),
    ];
    for i in 0..6u32 {
        ops.push(create(10 + i, "Text"));
        ops.push(set(10 + i, "value", Prop::Str("School fees".into())));
        ops.push(insert(2, i, 10 + i));
    }
    ops.extend([
        create(3, "Column"),
        set(3, "aspectRatio", Prop::Num(2.0)),
        create(4, "Column"),
        set(4, "height", Prop::Num(10.0)),
        set(4, "maxWidth", Prop::Num(120.0)),
        set(4, "minHeight", Prop::Num(40.0)),
        create(5, "Text"),
        set(5, "value", Prop::Str("word ".repeat(200))),
        set(5, "lines", Prop::Num(2.0)),
        create(6, "Text"),
        set(6, "value", Prop::Str("word".into())),
        insert(1, 0, 2),
        insert(1, 1, 3),
        insert(1, 2, 4),
        insert(1, 3, 5),
        insert(1, 4, 6),
        Op::Root { id: 1 },
    ]);
    l.apply(&ops);
    l.compute(&mut Approx);
    let f = |id| l.frame(id).unwrap();
    assert!(f(15).y > f(10).y, "the row wraps: {:?}", f(15));
    assert!(f(2).width <= 390.0);
    assert_eq!(f(3).height, 195.0, "390 wide at 2:1");
    assert_eq!((f(4).width, f(4).height), (120.0, 40.0));
    assert_eq!(f(5).height, 2.0 * f(6).height, "two lines high");
}

#[test]
fn markdown_measures_as_shown() {
    assert_eq!(plain("Pay **GHS 20** to *Ama*"), "Pay GHS 20 to Ama");
    assert_eq!(
        plain("~~old~~ `new` [terms](https://x.y/a)"),
        "old new terms"
    );
    assert_eq!(plain("2 * 3 [no link"), "2  3 [no link");
}

#[test]
fn larger_text_lays_out_taller() {
    let mut l = Layout::new(390.0, 844.0);
    l.apply(&[
        create(1, "Column"),
        create(2, "Text"),
        set(2, "value", Prop::Str("Balance".into())),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    let before = l.frame(2).unwrap().height;
    l.set_text_scale(1.5);
    l.compute(&mut Approx);
    let after = l.frame(2).unwrap().height;
    assert!(after > before * 1.3, "{before} -> {after}");
}

#[test]
fn a_padded_lists_rows_fit_inside_it() {
    let mut l = Layout::default();
    l.apply(&[
        create(1, "Column"),
        create(2, "List"),
        set(2, "padding", Prop::Num(16.0)),
        set(2, "count", Prop::Num(10.0)),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    assert_eq!(l.cell_width(2), Some(358.0));
}

#[test]
fn a_gridded_list_is_columns_gap_apart() {
    let mut l = Layout::default();
    l.apply(&[
        create(1, "Column"),
        create(2, "List"),
        set(2, "columns", Prop::Num(3.0)),
        set(2, "gap", Prop::Num(6.0)),
        set(2, "count", Prop::Num(10.0)),
        insert(1, 0, 2),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    // A native list's cell: a third of 390, less two gaps.
    assert_eq!(l.cell_width(2), Some(126.0));

    // Rows in the tree (no native list): a grid, with titles across it.
    let mut l = Layout::default();
    let mut ops = vec![create(1, "List"), set(1, "columns", Prop::Num(2.0))];
    ops.push(create(2, "SectionHeader"));
    ops.push(set(2, "title", Prop::Str("July".into())));
    ops.push(insert(1, 0, 2));
    for (i, id) in (3..6).enumerate() {
        ops.push(create(id, "Cell"));
        ops.push(set(id, "height", Prop::Num(40.0)));
        ops.push(insert(1, i as u32 + 1, id));
    }
    ops.push(Op::Root { id: 1 });
    l.apply(&ops);
    l.compute(&mut Approx);
    let (h, a, b, c) = (
        l.frame(2).unwrap(),
        l.frame(3).unwrap(),
        l.frame(4).unwrap(),
        l.frame(5).unwrap(),
    );
    assert_eq!(h.width, 390.0);
    assert_eq!((a.y, a.width), (b.y, 195.0));
    assert!(b.x > a.x && c.y > a.y, "{a:?} {b:?} {c:?}");
}

#[test]
fn a_field_makes_room_for_its_error() {
    let height = |error: &str| {
        let mut l = Layout::default();
        l.apply(&[
            create(1, "Column"),
            set(1, "width", Prop::Num(300.0)),
            create(2, "TextField"),
            set(2, "placeholder", Prop::Str("PIN".into())),
            set(2, "error", Prop::Str(error.into())),
            insert(1, 0, 2),
            Op::Root { id: 1 },
        ]);
        l.compute(&mut Approx);
        let f = l.frame(2).unwrap();
        assert_eq!(f.width, 300.0, "a field fills its column");
        f.height
    };
    let (plain, wrong) = (height(""), height("That PIN isn't right."));
    assert!(plain >= 40.0, "{plain}");
    assert!(wrong > plain + crate::FIELD_ERROR_GAP, "{plain} {wrong}");
}

/// A right-to-left language: the root says `rtl`, and every frame is
/// mirrored in its parent, so a row runs from the right.
#[test]
fn right_to_left_mirrors_rows() {
    let mut ops = vec![create(9, "App"), set(9, "rtl", Prop::Bool(true))];
    ops.extend(
        screen()
            .into_iter()
            .filter(|o| !matches!(o, Op::Root { .. })),
    );
    ops.extend([insert(9, 0, 1), Op::Root { id: 9 }]);
    let mut l = Layout::new(360.0, 640.0);
    l.apply(&ops);
    l.compute(&mut Approx);
    assert!(l.rtl());
    let (total, amount) = (l.frame(4).unwrap(), l.frame(6).unwrap());
    // "Total" ends at the right padding; "GHS 5" starts at the left one.
    assert!(
        (total.x + total.width - (360.0 - 16.0)).abs() < 0.5,
        "{total:?}"
    );
    assert!((amount.x - 16.0).abs() < 0.5, "{amount:?}");
    // The frames hosts get are mirrored too, relative to the parent.
    let frames = l.frame_ops();
    let x_of = |id: u32| {
        frames.iter().find_map(|o| match o {
            Op::Frame { id: i, x, .. } if *i == id => Some(*x),
            _ => None,
        })
    };
    assert!(x_of(4).unwrap() > x_of(6).unwrap());
    // Back to a left-to-right language.
    l.apply(&[Op::Unset {
        id: 9,
        name: "rtl".into(),
    }]);
    l.compute(&mut Approx);
    assert!(!l.rtl());
    assert!((l.frame(4).unwrap().x - 16.0).abs() < 0.5);
}

/// A screen pushed inside a tab (`Tabs(stacks: true)`) sits above the tab
/// bar in a right-to-left language too, filling the width.
#[test]
fn a_screen_in_a_tab_stays_above_the_bar_right_to_left() {
    let mut l = Layout::new(360.0, 640.0);
    l.apply(&[
        create(1, "App"),
        set(1, "rtl", Prop::Bool(true)),
        create(2, "Main"),
        set(2, "depth", Prop::Num(1.0)),
        create(3, "Tabs"),
        create(4, "Screen"),
        insert(3, 0, 4),
        insert(2, 0, 3),
        insert(1, 0, 2),
        create(5, "Detail"),
        set(5, "depth", Prop::Num(2.0)),
        set(5, "tab", Prop::Num(0.0)),
        create(6, "Screen"),
        insert(5, 0, 6),
        insert(1, 1, 5),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Approx);
    assert!(l.rtl());
    let f = l.frame(5).unwrap();
    assert_eq!(
        (f.x, f.y, f.width, f.height),
        (0.0, 0.0, 360.0, 640.0 - TAB_BAR)
    );
    let frames = l.frame_ops();
    let x = frames.iter().find_map(|o| match o {
        Op::Frame { id: 5, x, .. } => Some(*x),
        _ => None,
    });
    assert_eq!(x, Some(0.0));
}

/// Under a bar that floats over a tab's page (iOS 26), each screen on the
/// page runs down under the bar but ends its content above it: a map that
/// fills the screen, or the last row, isn't hidden behind the bar.
#[test]
fn screens_on_a_tab_page_keep_room_for_a_floating_bar() {
    let mut l = Layout::new(300.0, 600.0);
    l.apply(&[
        create(10, "App"),
        create(1, "Tabs"),
        create(2, "Tab"),
        create(3, "HomeTab"),
        create(4, "Screen"),
        create(5, "Map"),
        insert(4, 0, 5),
        insert(3, 0, 4),
        insert(2, 0, 3),
        insert(1, 0, 2),
        insert(10, 0, 1),
        Op::Root { id: 10 },
    ]);
    l.set_tab_bar(-34.0);
    l.compute(&mut Approx);
    // No cover said: the map fills the page, down to the edge.
    let full = l.frame(5).unwrap().height;
    l.set_tab_cover(90.0);
    l.compute(&mut Approx);
    assert_eq!(
        l.frame(4).unwrap().height,
        634.0,
        "the screen runs under the bar"
    );
    assert_eq!(
        l.frame(5).unwrap().height,
        full - 90.0,
        "its content ends above it"
    );

    // Pushed in the tab (`Tabs(stacks: true)`), the same; a screen pushed
    // over the whole app isn't under the bar.
    l.apply(&[
        create(6, "Branches"),
        set(6, "depth", Prop::Num(2.0)),
        set(6, "tab", Prop::Num(0.0)),
        create(7, "Screen"),
        create(8, "Map"),
        insert(7, 0, 8),
        insert(6, 0, 7),
        insert(10, 1, 6),
    ]);
    l.compute(&mut Approx);
    assert_eq!(l.frame(8).unwrap().height, full - 90.0);
    l.apply(&[Op::Unset {
        id: 6,
        name: "tab".into(),
    }]);
    l.compute(&mut Approx);
    assert_eq!(l.frame(8).unwrap().height, 600.0 - (634.0 - full));
}

#[test]
fn a_segmented_picker_is_its_control_and_padding_goes_around_it() {
    let picker = |id: u32, padding: Option<f64>| {
        let mut ops = vec![
            create(id, "Picker"),
            set(id, "style", Prop::Token("segmented".into())),
            set(
                id,
                "options",
                Prop::Str("All\nTransfers\nCards\nBills".into()),
            ),
        ];
        if let Some(p) = padding {
            ops.push(set(id, "padding", Prop::Num(p)));
        }
        ops
    };
    let mut ops = vec![create(1, "Column")];
    ops.extend(picker(2, None));
    ops.extend(picker(3, Some(12.0)));
    ops.extend([insert(1, 0, 2), insert(1, 1, 3), Op::Root { id: 1 }]);
    let mut l = Layout::default();
    l.apply(&ops);
    l.compute(&mut Approx);
    // The control is as tall as UIKit draws one; `padding: 12` adds room
    // around it, never squeezes it.
    assert_eq!(l.frame(2).unwrap().height, SEGMENT_HEIGHT);
    assert_eq!(l.frame(3).unwrap().height, SEGMENT_HEIGHT + 24.0);
}

/// A view alone in a 390-wide column, with these props.
fn alone(kind: &str, props: &[(&str, Prop)]) -> Frame {
    let mut l = Layout::new(390.0, 844.0);
    let mut ops = vec![create(1, "Column"), create(2, kind)];
    for (k, v) in props {
        ops.push(set(2, k, v.clone()));
    }
    ops.extend([insert(1, 0, 2), Op::Root { id: 1 }]);
    l.apply(&ops);
    l.compute(&mut Approx);
    l.frame(2).unwrap()
}

#[test]
fn a_chart_is_as_wide_as_its_column_and_180_tall_unless_given_a_height() {
    let f = alone("Chart", &[("values", Prop::Str("1\n2".into()))]);
    assert_eq!((f.width, f.height), (390.0, CHART_HEIGHT));
    let f = alone("Chart", &[("height", Prop::Num(120.0))]);
    assert_eq!((f.width, f.height), (390.0, 120.0));
}

#[test]
fn a_qr_code_is_a_200_point_square_or_as_wide_as_its_width() {
    let f = alone("QRCode", &[("value", Prop::Str("LPA:1$a$b".into()))]);
    assert_eq!((f.width, f.height), (QR_SIZE, QR_SIZE));
    let f = alone("QRCode", &[("width", Prop::Num(260.0))]);
    assert_eq!((f.width, f.height), (260.0, 260.0));
}

#[test]
fn a_ring_is_square_and_a_progress_bar_is_not() {
    let ring = Prop::Token("ring".into());
    let f = alone("Progress", &[("style", ring.clone())]);
    assert_eq!((f.width, f.height), (RING_SIZE, RING_SIZE));
    let f = alone("Progress", &[("style", ring), ("width", Prop::Num(160.0))]);
    assert_eq!((f.width, f.height), (160.0, 160.0));
    let f = alone("Progress", &[("value", Prop::Num(0.5))]);
    assert_eq!((f.width, f.height), (390.0, 24.0));
}

/// Bold glyphs twice as wide: what a host asks for shows in the sizes.
struct Heavy;

impl Measure for Heavy {
    fn text(&mut self, text: &str, font: f32, max_width: Option<f32>) -> (f32, f32) {
        Approx.text(text, font, max_width)
    }
    fn styled_text(&mut self, text: &str, font: f32, bold: bool, w: Option<f32>) -> (f32, f32) {
        let (width, height) = Approx.text(text, font, w.map(|w| if bold { w / 2.0 } else { w }));
        (if bold { width * 2.0 } else { width }, height)
    }
}

/// A `RichText` paragraph (ADR-040) measures as its words, bold when some
/// of them are, so its last line is never cut off.
#[test]
fn a_paragraph_with_bold_runs_measures_bold() {
    let words = "The court ruled on the case today and the bench rose";
    let runs = |bold: bool| {
        twila_ui_proto::runs::encode(&[
            twila_ui_proto::runs::Run {
                text: "The court ".into(),
                ..Default::default()
            },
            twila_ui_proto::runs::Run {
                text: words["The court ".len()..].into(),
                bold,
                ..Default::default()
            },
        ])
    };
    let mut l = Layout::new(200.0, 844.0);
    l.apply(&[
        create(1, "Column"),
        create(2, "Text"),
        set(2, "value", Prop::Str(words.into())),
        set(2, "runs", Prop::Str(runs(true))),
        create(3, "Text"),
        set(3, "value", Prop::Str(words.into())),
        set(3, "runs", Prop::Str(runs(false))),
        insert(1, 0, 2),
        insert(1, 1, 3),
        Op::Root { id: 1 },
    ]);
    l.compute(&mut Heavy);
    let (bold, plain) = (l.frame(2).unwrap(), l.frame(3).unwrap());
    assert!(bold.height > plain.height, "{bold} vs {plain}");
}

/// `Screen { Feed() }`, where `component Feed { view { List(...) } }`: the
/// list fills the screen as it does written straight in it, through the
/// component's node and one inside it, on a phone (a native list, `count`)
/// and with the rows in the tree (headless).
#[test]
fn a_list_in_a_component_fills_the_screen() {
    for native in [true, false] {
        let mut ops = vec![
            create(1, "Screen"),
            create(2, "@Feed"),
            create(3, "@Rows"),
            create(4, "List"),
            insert(1, 0, 2),
            insert(2, 0, 3),
            insert(3, 0, 4),
        ];
        if native {
            ops.push(set(4, "count", Prop::Num(3.0)));
        } else {
            for (i, id) in (10..13).enumerate() {
                ops.push(create(id, "Cell"));
                ops.push(set(id, "height", Prop::Num(40.0)));
                ops.push(insert(4, i as u32, id));
            }
        }
        ops.push(Op::Root { id: 1 });
        let mut l = Layout::new(402.0, 874.0);
        l.apply(&ops);
        l.compute(&mut Approx);
        let (screen, list) = (l.frame(1).unwrap(), l.frame(4).unwrap());
        assert_eq!(list.width, 402.0, "native: {native}");
        assert_eq!(list.height, screen.height - 56.0, "native: {native}");

        // A component with nothing that fills stays its content's height.
        l.apply(&[
            Op::Remove {
                parent: 3,
                child: 4,
            },
            create(5, "Text"),
            set(5, "value", Prop::Str("Nothing yet".into())),
            insert(3, 0, 5),
        ]);
        l.compute(&mut Approx);
        assert_eq!(l.frame(2).unwrap().height, l.frame(5).unwrap().height);
    }
}

/// A list of data with no room given (in a column in a `Scroll`) shows
/// nothing on a phone; headless, with its rows in the tree, it's laid out
/// the same, so tests see what the phone does.
#[test]
fn a_list_with_no_room_is_empty_headless_too() {
    for native in [true, false] {
        let mut ops = vec![
            create(1, "Scroll"),
            create(2, "Column"),
            create(3, "List"),
            insert(1, 0, 2),
            insert(2, 0, 3),
        ];
        if native {
            ops.push(set(3, "count", Prop::Num(2.0)));
        } else {
            for (i, id) in (10..12).enumerate() {
                ops.push(create(id, "Cell"));
                ops.push(set(id, "height", Prop::Num(40.0)));
                ops.push(insert(3, i as u32, id));
            }
        }
        ops.push(Op::Root { id: 1 });
        let mut l = Layout::default();
        l.apply(&ops);
        l.compute(&mut Approx);
        assert_eq!(l.frame(3).unwrap().height, 0.0, "native: {native}");
    }
}
