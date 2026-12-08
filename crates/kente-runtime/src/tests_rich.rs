//! `RichText` (ADR-040) and `List(more:)` (ADR-041) on the headless host.

use kente_ui_proto::Prop;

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
        Some(Prop::Str(r)) => kente_ui_proto::runs::decode(r),
        other => panic!("{other:?}"),
    };
    assert!(runs[1].italic && runs[1].text == "this");
}

#[test]
fn rich_text_lays_out_and_scrolls() {
    let mut h = article("");
    let frames = h.dump_frames();
    let img = described_image(&h);
    let f = h.layout.frame(img).unwrap();
    assert!(f.width > 100.0 && (f.width / f.height - 2.0).abs() < 0.05, "{frames}");
    // The article runs past the window, inside the scroll.
    let last = h.find("Shorter", "tap").unwrap();
    assert!(h.layout.frame(last).unwrap().y > 800.0, "{frames}");
}
