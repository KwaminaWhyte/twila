//! `RichText` (ADR-040) and `List(more:)` (ADR-041) on the headless host.

use twila_ui_proto::Prop;

use crate::headless::Headless;
use crate::tests::inline;

const ARTICLE: &str = r#"<h2>Background</h2><p>The <strong>Supreme Court</strong> ruled on the <a href=\"/news/earlier-case\">earlier case</a> and the <a href=\"https://law.example/act\">Act</a>.</p><blockquote><p>Justice delayed.</p></blockquote><ul><li>Twenty-one days</li><li>Relisted</li></ul><figure><img src=\"/uploads/court.jpg\" alt=\"The court\" width=\"800\" height=\"400\"><figcaption>The bench</figcaption></figure><iframe src=\"https://www.youtube.com/embed/abc123\" title=\"The ruling\"></iframe><table><tr><th>Court</th><th>Cases</th></tr><tr><td>High</td><td>40</td></tr></table><script>alert(1)</script>"#;

fn article(open: &str) -> Headless {
    inline(&format!(
        r#"
app Reader {{
  state opened = ""
  state body = "{ARTICLE}"
  view {{
    Scroll {{
      Text("Opened: {{opened}}")
      RichText(body, base: "https://news.example/news/today"{open})
      Button("Shorter") {{ body = "<p>Only <em>this</em>.</p>" }}
    }}
  }}
}}
"#
    ))
}

fn described_image(h: &Headless) -> u32 {
    h.tree
        .walk()
        .into_iter()
        .find(|id| {
            h.tree.nodes[id].kind == "Image" && h.tree.nodes[id].props.contains_key("description")
        })
        .expect("an image with words")
}

#[test]
fn rich_text_shows_the_article_as_views() {
    let h = article("");
    for words in [
        "Background",
        "The Supreme Court ruled on the earlier case and the Act.",
        "Justice delayed.",
        "Twenty-one days",
        "The bench",
        "Watch on YouTube",
        "The ruling",
        "Court",
        "40",
    ] {
        assert!(h.sees(words), "{words}: {}", h.dump());
    }
    assert!(!h.sees("alert"), "{}", h.dump());
    let spoken = h.spoken();
    for stop in [
        "Background, heading",
        "earlier case, link",
        "Act, link",
        "The court, image",
    ] {
        assert!(spoken.iter().any(|s| s == stop), "{stop}: {spoken:#?}");
    }
    // The picture's address is read from the article's page.
    let img = described_image(&h);
    assert_eq!(
        h.tree.nodes[&img].props.get("source"),
        Some(&Prop::Str("https://news.example/uploads/court.jpg".into()))
    );
    assert_eq!(
        h.tree.nodes[&img].props.get("aspectRatio"),
        Some(&Prop::Num(2.0))
    );
}

#[test]
fn rich_text_links_open_on_the_phone_or_run_open() {
    // No `open:`: the phone opens them, as `Link.open` would.
    let mut h = article("");
    h.tap("earlier case").unwrap();
    h.tap("Watch on YouTube").unwrap();
    assert_eq!(
        h.rt.handed_off(),
        [
            "opened https://news.example/news/earlier-case",
            "opened https://www.youtube.com/watch?v=abc123"
        ]
    );
    // With `open:`, the app routes them.
    let mut h = article(", open: { link in opened = link.path }");
    h.tap("earlier case").unwrap();
    assert!(h.sees("Opened: news/earlier-case"), "{}", h.dump());
    h.tap("Act").unwrap();
    assert!(h.sees("Opened: act"), "{}", h.dump());
    assert!(h.rt.handed_off().is_empty());
    // As a host sends it: the paragraph and the address.
    let (para, _) = h.screen().link_run("earlier case", true).unwrap();
    h.rt.native_event(para, "open", r#"["https://news.example/x"]"#)
        .unwrap();
    h.sync();
    assert!(h.sees("Opened: x"), "{}", h.dump());
}

#[test]
fn rich_text_follows_its_article() {
    let mut h = article("");
    h.tap("Shorter").unwrap();
    assert!(h.sees("Only this."), "{}", h.dump());
    assert!(!h.sees("Background"), "{}", h.dump());
    let para = h
        .tree
        .walk()
        .into_iter()
        .find(|id| h.tree.nodes[id].props.get("value") == Some(&Prop::Str("Only this.".into())))
        .unwrap();
    let runs = match h.tree.nodes[&para].props.get("runs") {
        Some(Prop::Str(r)) => twila_ui_proto::runs::decode(r),
        other => panic!("{other:?}"),
    };
    assert!(runs[1].italic && runs[1].text == "this");
}

const PAGED: &str = r#"
use time

app Feed {
  state items = (1..20).map { "Story {it}" }
  state loads = 0
  view {
    Column(grow: 1) {
      Text("Loads: {loads}")
      List(items, refresh: { items = (1..20).map { "Story {it}" } }, more: {
        loads += 1
        await time.sleep(1.0)
        let next = items.count + 1
        for n in next..next + 19 {
          items.append("Story {n}")
        }
      }, sections: { s in if s.count > 8 { "Later" } else { "First" } }) { s in
        Text(s)
      }
    }
  }
}
"#;

#[test]
fn a_list_loads_more_once_at_a_time() {
    let mut h = inline(PAGED);
    assert!(!h.sees("Story 21"));
    let list = h.screen().more_list().unwrap();
    assert_eq!(
        h.tree.nodes[&list].props.get("loadsMore"),
        Some(&Prop::Bool(true))
    );
    h.scroll_to_end().unwrap();
    assert_eq!(
        h.tree.nodes[&list].props.get("loadingMore"),
        Some(&Prop::Bool(true))
    );
    assert!(
        h.spoken().iter().any(|s| s == "Loading more"),
        "{:?}",
        h.spoken()
    );
    // Again while it runs: nothing more starts.
    h.scroll_to_end().unwrap();
    h.rt.load_more(list).unwrap();
    assert!(h.sees("Loads: 1"), "{}", h.dump());
    h.pass(1.0);
    assert!(h.sees("Story 21") && h.sees("Story 40"), "{}", h.dump());
    assert_eq!(
        h.tree.nodes[&list].props.get("loadingMore"),
        Some(&Prop::Bool(false))
    );
    // Done, it may run again.
    h.scroll_to_end().unwrap();
    assert!(h.sees("Loads: 2"), "{}", h.dump());
    h.pass(1.0);
    assert!(h.sees("Story 60"), "{}", h.dump());
    // Without `more:`, a clear error.
    let mut plain =
        inline("app A {\n  view {\n    List([1, 2]) { n in\n      Text(\"{n}\")\n    }\n  }\n}\n");
    assert!(plain.scroll_to_end().unwrap_err().contains("more:"));
}

#[test]
fn a_list_gone_while_it_loads_more_gets_no_more_ops() {
    // A chip picked while the next page loads puts another list in its
    // place; the old page finishing must not name the old list's node, or
    // a host mirroring the tree (`twila test --android`) loses track.
    let mut h = inline(
        r#"
use time

app Feed {
  state kind = "All"
  state items = (1..20).map { "Story {it}" }
  view {
    Column(grow: 1) {
      Button("Interview") {
        kind = "Interview"
        items = []
        await time.sleep(0.5)
        items = ["Interview 1"]
      }
      if items.isEmpty {
        Text("Loading stories")
      } else {
        List(items, more: {
          await time.sleep(1.0)
          if kind == "All" {
            items.append("Story 21")
          }
        }) { s in
          Text(s)
        }
      }
    }
  }
}
"#,
    );
    h.scroll_to_end().unwrap();
    h.tap("Interview").unwrap();
    assert!(h.sees("Loading stories"), "{}", h.dump());
    h.pass(2.0);
    assert!(h.sees("Interview 1"), "{}", h.dump());
    let bad: Vec<_> = h.rt.log.iter().filter(|l| l.starts_with("host:")).collect();
    assert!(bad.is_empty(), "{bad:?}");
}

/// A native list (rows bound as they show) loads more the same way.
#[test]
fn a_native_list_loads_more() {
    let c = twila_types::check_single(PAGED);
    let mut rt = crate::Runtime::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(crate::MemoryStorage::default()),
    );
    rt.virtual_lists = true;
    rt.launch(None);
    let ops = rt.take_ops();
    let list = ops
        .iter()
        .find_map(|o| match o {
            twila_ui_proto::Op::Create { id, kind } if kind == "List" => Some(*id),
            _ => None,
        })
        .unwrap();
    assert!(rt.bind_row(list, 19, None).is_some());
    rt.load_more(list).unwrap();
    assert!(rt.loading_more(list));
    rt.advance(1.0);
    assert!(!rt.loading_more(list));
    let ops = rt.take_ops();
    assert!(ops.iter().any(|o| matches!(o, twila_ui_proto::Op::Set { id, name, value: Prop::Num(n) } if *id == list && name == "count" && *n == 40.0)), "{ops:?}");
}

#[test]
fn rich_text_lays_out_and_scrolls() {
    let mut h = article("");
    let frames = h.dump_frames();
    let img = described_image(&h);
    let f = h.layout.frame(img).unwrap();
    assert!(
        f.width > 100.0 && (f.width / f.height - 2.0).abs() < 0.05,
        "{frames}"
    );
    // The article runs past the window, inside the scroll.
    let last = h.find("Shorter", "tap").unwrap();
    assert!(h.layout.frame(last).unwrap().y > 800.0, "{frames}");
}

#[test]
fn built_in_records_are_json_objects() {
    let h = inline("app A {\n  view { Text(\"hi\") }\n}\n");
    let at = twila_vm::location(5.5, -0.25, 10.0);
    assert_eq!(
        twila_vm::json::encode(&h.rt.vm, &at),
        r#"{"latitude":5.5,"longitude":-0.25,"accuracy":10}"#
    );
}

const PAPER: &str = r#"
component Sticker {
  state turn = 0.0
  state size = 1.0
  state ended = 0
  view {
    Text("Sun {turn} {size} {ended}", rotation: turn, tracking: 2)
  }
  on rotate(r) { turn = r.angle }
  on rotateEnd(r) { ended += 1 }
  on pinch(p) { size = p.scale }
  on pinchEnd(p) { ended += 10 }
}

app Paper {
  state first = 3
  state ink: List<Point> = [(0, 0), (10, 0), (10, 10)]
  let days = (0..<40).map { "Day {it}" }
  view {
    Column(grow: 1) {
      Sticker()
      Text("First {first}")
      Button("Top", action: { first = 0 })
      Button("Draw", action: { ink.append((20, 30)) })
      Path(points: ink, thickness: 3, color: .primary)
      Column(width: 40, height: 40, border: .line, dashed: true, shadow: 4) { }
      List(days, at: $first) { d in Text(d) }
    }
  }
}
"#;

#[test]
fn two_fingers_turn_and_grow_a_view() {
    let mut h = inline(PAPER);
    h.gesture("Sun", "rotate", &["90"]).unwrap();
    assert!(h.sees("Sun 90 1 1"), "{}", h.dump());
    h.gesture("Sun", "pinch", &["2"]).unwrap();
    assert!(h.sees("Sun 90 2 11"), "{}", h.dump());
}

#[test]
fn a_list_follows_and_sets_its_first_row() {
    let mut h = inline(PAPER);
    let list = h.screen().placed_list().unwrap();
    let at = |h: &Headless| h.tree.nodes[&list].props.get("at").cloned();
    assert_eq!(at(&h), Some(Prop::Num(3.0)));
    // The person scrolls: the app hears it, and the list isn't moved back.
    h.rt.change(list, Prop::Num(7.0)).unwrap();
    h.sync();
    assert!(h.sees("First 7"), "{}", h.dump());
    // The app sets it: the list scrolls.
    h.tap("Top").unwrap();
    assert_eq!(at(&h), Some(Prop::Num(0.0)));
    h.scroll_to(12).unwrap();
    assert!(h.sees("First 12"), "{}", h.dump());
    assert_eq!(at(&h), Some(Prop::Num(12.0)));
}

#[test]
fn a_path_is_drawn_through_its_points() {
    let mut h = inline(PAPER);
    let path = h
        .tree
        .nodes
        .iter()
        .find(|(_, n)| n.kind == "Path")
        .map(|(id, _)| *id)
        .unwrap();
    let d = |h: &Headless| h.tree.nodes[&path].props.get("d").cloned();
    assert_eq!(
        d(&h),
        Some(Prop::Str("M 0 0 L 5 0 Q 10 0 10 5 L 10 10".into()))
    );
    h.tap("Draw").unwrap();
    assert_eq!(
        d(&h),
        Some(Prop::Str(
            "M 0 0 L 5 0 Q 10 0 10 5 Q 10 10 15 20 L 20 30".into()
        ))
    );
    let f = h.layout.frame(path).unwrap();
    assert_eq!(f.height, 30.0);
}

#[test]
fn a_button_that_closes_its_screen_ends_there() {
    for wait in ["", "await time.sleep(0.1)"] {
        let mut h = inline(&format!(
            r#"
use time

component Busy(act: fn() async) {{
  state busy = false
  on tap {{
    busy = true
    await act()
    busy = false
  }}
  view {{
    Column(says: "Send", role: .button) {{ Text("Send") }}
  }}
}}

screen Note returns String {{
  view {{
    Screen(title: "Note") {{ Busy(act: {{ await send() }}) }}
  }}
  fn send() async {{
    {wait}
    back with "hello"
  }}
}}

app Notes {{
  start Home()
}}

screen Home {{
  state got = "nothing"
  view {{
    Screen(title: "Home") {{
      Text("Got {{got}}")
      Button("Write") {{
        if let n = await go Note() {{ got = n }}
      }}
    }}
  }}
}}
"#
        ));
        h.tap("Write").unwrap();
        h.tap("Send").unwrap();
        h.wait_for("Got hello", 1.0);
        assert!(h.rt.crash.is_none(), "{}", h.dump());
        assert!(h.sees("Got hello"), "{}", h.dump());
        assert!(
            !h.rt.log.iter().any(|l| l.contains("crash")),
            "{:?}",
            h.rt.log
        );
    }
}

#[test]
fn a_component_taken_away_while_it_waits_ends_there() {
    let mut h = inline(
        r#"
use time

component Finder(taken: fn() async) {
  state busy = false
  on tap {
    busy = true
    await taken()
    busy = false
    if !busy { log("still here") }
  }
  view {
    Column(says: "Shoot", role: .button) { Text("Shoot") }
  }
}

app Snap {
  state shot = false
  state after = "waiting"
  view {
    Column {
      if shot { Text("Got it, {after}") } else { Finder(taken: { await keep() }) }
    }
  }
  fn keep() async {
    shot = true
    await time.sleep(0.1)
    after = "trimmed"
  }
}
"#,
    );
    h.tap("Shoot").unwrap();
    h.wait_for("Got it, trimmed", 1.0);
    assert!(h.sees("Got it, trimmed"), "{}", h.dump());
    assert!(h.rt.crash.is_none());
    assert!(
        !h.rt.log.iter().any(|l| l.contains("crash")),
        "{:?}",
        h.rt.log
    );
}

#[test]
fn confirm_asks_and_the_task_gets_the_answer() {
    let mut h = inline(
        r#"
app Plans {
  state said = "nothing"
  view {
    Column {
      Text("Said {said}")
      Button("Delete") {
        let sure = await confirm("Delete this plan?", yes: "Remove", no: "Keep", destructive: true)
        said = if sure { "yes" } else { "no" }
      }
      Button("Share") {
        said = if await confirm("Share it?", yes: "Go") { "shared" } else { "kept" }
      }
    }
  }
}
"#,
    );
    h.tap("Delete").unwrap();
    assert!(h.sees("Delete this plan?"), "{}", h.dump());
    assert!(!h.rt.busy(), "the person takes as long as they like");
    h.tap("Keep").unwrap();
    assert!(h.sees("Said no"), "{}", h.dump());
    assert!(!h.sees("Delete this plan?"), "{}", h.dump());
    h.tap("Delete").unwrap();
    h.tap("Remove").unwrap();
    assert!(h.sees("Said yes"), "{}", h.dump());
    h.tap("Share").unwrap();
    h.tap("Cancel").unwrap();
    assert!(h.sees("Said kept"), "{}", h.dump());
}

#[test]
fn a_sleep_starts_when_its_asked_for_not_at_the_last_tick() {
    let mut h = inline(
        r#"use time

app Waits {
  state said = "nothing"
  on appear {
    await time.sleep(60)
    said = "a minute"
  }
  view {
    Column {
      Text("Said {said}")
      Button("Go") {
        await time.sleep(0.5)
        said = "done"
      }
    }
  }
}
"#,
    );
    // The host ticks, then sleeps until the minute is up; a tap comes long
    // after that tick.
    h.rt.host_tick(0.0);
    h.rt.call_ended();
    std::thread::sleep(std::time::Duration::from_millis(600));
    h.rt.call_began();
    h.tap("Go").unwrap();
    h.rt.call_ended();
    // Counted from the last tick, as the host counts.
    h.rt.host_tick(0.65);
    h.pass(0.0);
    assert!(h.sees("Said nothing"), "{}", h.dump());
    h.rt.host_tick(0.6);
    h.pass(0.0);
    assert!(h.sees("Said done"), "{}", h.dump());
}

#[test]
fn passing_time_counts_every_sleep_once_however_long_ago_the_last_tick_was() {
    let mut h = inline(
        r#"use time

app Countdown {
  state left = 60
  on appear {
    while left > 0 {
      await time.sleep(1.0)
      left -= 1
    }
  }
  view { Text("{left} left") }
}
"#,
    );
    h.rt.host_tick(0.0);
    h.rt.call_ended();
    std::thread::sleep(std::time::Duration::from_millis(300));
    // `app.wait(30)` in a test on a phone, between two of its ticks.
    h.rt.call_began();
    h.rt.pass_time(30.0);
    h.rt.call_ended();
    h.rt.host_tick(0.3);
    h.pass(0.0);
    assert!(h.sees("30 left"), "{}", h.dump());
}

#[test]
fn a_test_writes_dates_as_the_app_it_launched_does() {
    use crate::testing::{Device, run_tests, run_tests_on};
    const SRC: &str = r#"fn day() -> Date {
  Date(2026, month: 12, day: 25)
}

app Day {
  state today = day()
  view { Text(today.format(style: .long)) }
}

test "in French" {
  let a = launch(Day(), locale: "fr")
  expect(a.sees(day().format(style: .long)))
}

test "in the first language again" {
  let a = launch(Day())
  expect(a.sees(day().format(style: .long)))
}
"#;
    /// A phone set to US English, showing the date as it writes it.
    struct Phone;
    impl Device for Phone {
        fn drive(&mut self, args: &[&str]) -> Result<String, String> {
            match args {
                ["launch", ..] => Ok(String::new()),
                ["locale"] => Ok("en-US\n".into()),
                ["sees", "Friday, December 25, 2026"] => Ok(String::new()),
                _ => Err(format!("{args:?}")),
            }
        }
    }
    let c = twila_types::check_single(SRC);
    assert!(c.user_files().all(|(f, _)| c.diagnostics(f).is_empty()));
    let module = std::rc::Rc::new(twila_vm::bytecode::compile(twila_mir::lower(&c)));
    let failed = |r: Vec<crate::testing::TestResult>| -> Vec<String> {
        r.into_iter().filter_map(|t| t.failure).collect()
    };
    assert_eq!(failed(run_tests(module.clone(), &[], None)), [""; 0]);
    let on_phone = run_tests_on(module, &mut Phone, Some("first language"));
    assert_eq!(failed(on_phone), [""; 0]);
}
