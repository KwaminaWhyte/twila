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
