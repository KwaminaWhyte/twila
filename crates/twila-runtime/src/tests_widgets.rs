//! Widgets and Live Activities (ADR-045) on the headless host.

use crate::headless::Headless;
use crate::tests::inline;

const APP: &str = r#"
use time

type Plan {
  name: String
  left: Float
  days: Int
}

theme {
  color primary = #29AAE2 / #5CC4EE
  color muted = #667085
  text caption = 12 semibold
}

pub component Pill(text: String) {
  view {
    Badge(text)
  }
}

widget DataLeft(plan: Plan = Plan(name: "Ghana 5 GB", left: 0.62, days: 12), size: WidgetSize = .small) {
  view {
    Widget(title: "Data left", description: "Data and days left on your eSIM", sizes: [.small, .medium], link: "click://esim/{plan.name}") {
      Column(gap: 6) {
        Text(plan.name, style: .caption, color: .primary)
        Progress(plan.left, style: .ring, label: "{plan.days} days")
        if size == .medium {
          Pill("Top up")
        }
      }
    }
  }
}

widget Install(step: Int = 1, size: WidgetSize = .lockScreen) {
  view {
    Widget {
      if size == .lockScreen || size == .expanded {
        Column {
          Text("Installing your eSIM")
          Text("{step} of 3", color: .muted)
          Progress(step.toFloat() / 3)
        }
      } else {
        Text("{step}/3")
      }
    }
  }
}

app Click {
  state step = 1
  state activity: LiveActivity? = none
  view {
    Column {
      DataLeft(size: .medium)
      Button("Update") {
        Widgets.update(DataLeft(plan: Plan(name: "Kenya 3 GB", left: 0.2, days: 2)))
      }
      Button("Tomorrow") {
        Widgets.update(DataLeft(plan: Plan(name: "Kenya 3 GB", left: 0.2, days: 1)), at: Date.now().adding(time.days(1)))
      }
      Button("Clear") { Widgets.clear() }
      Button("Start") { activity = await LiveActivity.start(Install(step: 1)) }
      Button("Next") {
        step += 1
        if let a = activity {
          await a.update(Install(step: step))
        }
      }
      Button("End") {
        if let a = activity {
          await a.end()
        }
      }
    }
  }
}
"#;

fn app() -> Headless {
    inline(APP)
}

#[test]
fn a_widget_is_drawn_at_each_of_its_sizes() {
    let mut h = app();
    h.tap("Update").unwrap();
    assert_eq!(h.rt.widget_words("DataLeft", "small"), "Kenya 3 GB, 2 days");
    assert_eq!(
        h.rt.widget_words("DataLeft", "medium"),
        "Kenya 3 GB, 2 days, Top up"
    );
    assert_eq!(h.rt.widget_words("DataLeft", "large"), "");
    let t = &h.rt.widget_timelines()["DataLeft"];
    let drawn = &t.entries[0].1;
    assert_eq!(drawn.title, "Data left");
    assert_eq!(drawn.description, "Data and days left on your eSIM");
    assert_eq!(drawn.sizes, ["small", "medium"]);
    let small = drawn.view("small").unwrap().json();
    assert_eq!(
        small,
        concat!(
            r##"{"view":"Widget","description":"Data and days left on your eSIM","link":"click://esim/Kenya 3 GB","sizes":"small medium","title":"Data left","children":["##,
            r##"{"view":"Column","gap":6,"children":["##,
            r##"{"view":"Text","color":"#29AAE2/#5CC4EE","fontSize":12,"fontWeight":"semibold","style":"caption","value":"Kenya 3 GB"},"##,
            r##"{"view":"Progress","color":"#29AAE2/#5CC4EE","label":"2 days","style":"ring","value":0.2}]}]}"##
        )
    );
    // A component inside is its views.
    let medium = drawn.view("medium").unwrap().json();
    assert!(medium.contains(r#"{"view":"Badge""#), "{medium}");
    assert!(medium.contains(r#""value":"Top up""#), "{medium}");
    // Drawing it left nothing behind on the screen.
    assert!(h.sees("Ghana 5 GB"), "{}", h.dump());
    assert!(!h.sees("Kenya 3 GB"), "{}", h.dump());
}

#[test]
fn a_planned_entry_shows_from_its_time() {
    let mut h = app();
    h.tap("Update").unwrap();
    h.tap("Tomorrow").unwrap();
    let t = &h.rt.widget_timelines()["DataLeft"];
    assert_eq!(t.entries.len(), 2);
    let json = t.json();
    assert!(json.starts_with(r#"{"entries":[{"at":"#), "{json}");
    assert_eq!(h.rt.widget_words("DataLeft", "small"), "Kenya 3 GB, 2 days");
    h.rt.skip(86_400.0 + 1.0);
    assert_eq!(h.rt.widget_words("DataLeft", "small"), "Kenya 3 GB, 1 days");
    // Now replaces what was planned.
    h.tap("Update").unwrap();
    assert_eq!(h.rt.widget_timelines()["DataLeft"].entries.len(), 1);
    h.tap("Clear").unwrap();
    assert_eq!(h.rt.widget_words("DataLeft", "small"), "");
}

#[test]
fn placeholders_draw_each_widget_with_its_defaults() {
    let mut h = app();
    let all = h.rt.widget_placeholders();
    let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["DataLeft", "Install"]);
    assert_eq!(all[0].view("small").unwrap().words(), "Ghana 5 GB, 12 days");
    // A widget with no `sizes:` comes small and medium.
    assert_eq!(all[1].sizes, ["small", "medium"]);
    assert_eq!(all[1].title, "Install");
}

#[test]
fn a_live_activity_starts_updates_and_ends() {
    let mut h = app();
    h.tap("Start").unwrap();
    h.pass(0.0);
    assert_eq!(
        h.rt.live_activities(),
        ["Install: Installing your eSIM, 1 of 3"]
    );
    h.tap("Next").unwrap();
    h.pass(0.0);
    assert_eq!(
        h.rt.live_activities(),
        ["Install: Installing your eSIM, 2 of 3"]
    );
    let a = &h.rt.activities[0];
    assert_eq!(a.drawn.view("compactTrailing").unwrap().words(), "2/3");
    assert_eq!(a.drawn.view("minimal").unwrap().words(), "2/3");
    // Small enough for ActivityKit's 4 KB.
    assert!(a.drawn.json().len() < 4096, "{}", a.drawn.json().len());
    h.tap("End").unwrap();
    h.pass(0.0);
    assert!(h.rt.live_activities().is_empty());
}

#[test]
fn a_widget_in_the_app_is_a_card_its_size() {
    let h = app();
    let card = h.tree.walk().into_iter().find(|id| {
        h.tree.nodes[id].kind == "Column"
            && h.tree.nodes[id].props.get("width").map(|p| p.to_string()) == Some("338".into())
    });
    assert!(card.is_some(), "{}", h.dump());
}
