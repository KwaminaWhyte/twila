//! What other frameworks call things, and how Twila says them (ADR-051).
//!
//! People and agents arrive from SwiftUI, Compose, Flutter, React, Swift,
//! Kotlin and TypeScript, and write the names they know: `VStack`,
//! `onClick`, `items.length`, `print`. A typo search can't help there
//! (`VStack` is one letter from `Stack`, which is something else), so the
//! checker asks these tables first, and says what Twila's word is and,
//! where a rename is all it takes, offers it as a fix.

/// Twila's way to say a name from elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Idiom {
    /// Twila's word. A fix puts it in place of the name when `rename`.
    pub twila: &'static str,
    /// True when writing `twila` in the name's place is the whole change.
    pub rename: bool,
    /// One line: how Twila says it.
    pub note: &'static str,
}

const fn to(twila: &'static str, note: &'static str) -> Idiom {
    Idiom {
        twila,
        rename: true,
        note,
    }
}

const fn say(twila: &'static str, note: &'static str) -> Idiom {
    Idiom {
        twila,
        rename: false,
        note,
    }
}

/// A view named the way another framework names it: `VStack`, `FlatList`.
pub fn view(name: &str) -> Option<Idiom> {
    Some(match name {
        "VStack" | "LazyVStack" | "View" | "Container" | "Form" | "Section" | "Group" | "Div"
        | "div" | "Fragment" => to(
            "Column",
            "`Column` puts views one under another (`gap:` spaces them)",
        ),
        "HStack" | "LazyHStack" => to("Row", "`Row` puts views side by side"),
        "ZStack" | "Box" | "Overlay" => to(
            "Stack",
            "`Stack` puts views on top of each other, later ones in front",
        ),
        "ScrollView" | "SingleChildScrollView" => to("Scroll", "`Scroll` scrolls what's in it"),
        "FlatList" | "SectionList" | "ListView" | "LazyColumn" | "RecyclerView" | "LazyVGrid"
        | "GridView" => to(
            "List",
            "`List(items) { item in ... }` is the native recycled list",
        ),
        "ForEach" => say(
            "for",
            "write `for item in items { ... }` in a view, or `List(items) { item in ... }` for a long list",
        ),
        "ProgressView" | "ActivityIndicator" | "CircularProgressIndicator" | "Loader" => {
            to("Spinner", "`Spinner()` shows that something is loading")
        }
        "LinearProgressIndicator" | "ProgressBar" => {
            to("Progress", "`Progress(0.6)` is a bar that fills")
        }
        "TextInput" | "EditText" | "SecureField" | "TextFormField" | "OutlinedTextField"
        | "Input" | "input" => to(
            "TextField",
            "`TextField(\"Name\", text: $name)`; `secure: true` hides what's typed",
        ),
        "Switch" => to("Toggle", "`Toggle(\"Wi-Fi\", on: $wifi)`"),
        "Img" | "img" | "AsyncImage" | "NetworkImage" | "FastImage" => to(
            "Image",
            "`Image(url)` loads a picture from the web or the app's assets",
        ),
        "Label" | "TextView" | "Span" | "span" | "Paragraph" | "P" => {
            to("Text", "`Text(\"Hello\")` shows words")
        }
        "NavigationView" | "NavigationStack" | "Scaffold" | "SafeAreaView" | "Page" => to(
            "Screen",
            "`Screen(title: \"Home\") { ... }` is a screen with the native bar",
        ),
        "TabView" | "BottomNavigation" | "NavigationBar" | "BottomNavigationBar" => to(
            "Tabs",
            "`Tabs { Tab(\"Home\", icon: \"house\") { ... } }` is the native tab bar",
        ),
        "Modal" | "BottomSheet" | "ModalBottomSheet" => to(
            "Sheet",
            "`Sheet(isPresented: $open) { ... }` slides up from the bottom",
        ),
        "AlertDialog" | "Dialog" => to(
            "Alert",
            "`Alert(\"Delete?\", isPresented: $asking)` is the platform's dialog",
        ),
        "SizedBox" | "Gap" => to("Spacer", "`Spacer(height: 16)` is empty room"),
        "HorizontalDivider" | "Hr" | "hr" => to("Divider", "`Divider()` is a thin line"),
        "NavigationLink" => say(
            "go",
            "a `Button(\"Details\") { go Detail(id: x) }` opens a screen",
        ),
        "TouchableOpacity" | "Pressable" | "TouchableHighlight" | "GestureDetector" | "InkWell"
        | "Clickable" => say(
            "Button",
            "use a `Button(\"Save\") { ... }`, or `on tap { ... }` in a `component` to make all of it tappable",
        ),
        "Card" => say(
            "Column",
            "a card is a `Column(padding: 16, radius: 12, background: .surface) { ... }`",
        ),
        "Center" => say(
            "Column",
            "`Column(align: .center, justify: .center) { ... }` centres what's in it",
        ),
        "Expanded" | "Flexible" => say("grow", "give the view `grow: 1` to take the room left"),
        "Padding" => say("padding", "give the view `padding: 16`"),
        _ => return None,
    })
}

/// A name from another language's standard library: `print`, `nil`.
pub fn value(name: &str) -> Option<Idiom> {
    Some(match name {
        "print" | "println" | "debugPrint" | "NSLog" | "console" => to(
            "log",
            "`log(\"sent {amount}\")` writes a line `twila dev` shows",
        ),
        "nil" | "null" | "undefined" | "None" | "NULL" | "Nothing" => {
            to("none", "Twila writes a missing value as `none`")
        }
        "True" | "TRUE" | "YES" => to("true", "Twila writes `true` and `false`"),
        "False" | "FALSE" | "NO" => to("false", "Twila writes `true` and `false`"),
        "this" => say(
            "self",
            "in a `type`'s method it's `self`; in a screen, use the state by its name",
        ),
        "navigate" | "navigateTo" | "push" | "navigation" | "router" | "navigator" => say(
            "go",
            "`go Detail(id: x)` opens a screen; `back` closes this one",
        ),
        "pop" | "dismiss" | "goBack" | "popBackStack" => {
            say("back", "`back` closes this screen (no `( )`)")
        }
        "min" | "max" | "Math" => say(
            "min",
            "numbers have them: `a.min(b)`, `a.max(b)`, `x.clamp(0..10)`",
        ),
        "len" => say("count", "lists and text have `.count`: `items.count`"),
        "str" | "toString" | "String" => {
            say("{x}", "put the value in text with `{ }`: `\"{count}\"`")
        }
        "int" | "float" => say(
            "Int.parse",
            "`Int.parse(text) catch { 0 }` reads a number from text; `x.round()` makes a `Float` whole",
        ),
        "range" => say(
            "..<",
            "a range is `0..<n` (without `n`) or `1..10` (with 10)",
        ),
        "setState" | "useState" | "mutableStateOf" => say(
            "state",
            "declare `state count = 0`, then change it in a handler: `count += 1`",
        ),
        "setTimeout" | "delay" | "sleep" => say(
            "time.sleep",
            "`await time.sleep(0.5)` waits (with `use time`)",
        ),
        "fetch" | "axios" => say(
            "http.get",
            "`let res = try await http.get(url)` (with `use http`), then `res.json<T>()`",
        ),
        "parseInt" | "parseFloat" | "Number" => say(
            "Int.parse",
            "`Int.parse(text) catch { 0 }` reads a number, with a value for when it isn't one",
        ),
        "alert" => say(
            "toast",
            "`toast(\"Saved\")` for a short message, or `await confirm(\"Delete?\", yes: \"Delete\")` for a question",
        ),
        _ => return None,
    })
}

/// A type named the way another language names it: `Array`, `number`.
pub fn type_name(name: &str) -> Option<Idiom> {
    Some(match name {
        "Array" | "ArrayList" | "MutableList" | "Vec" | "Vector" | "list" | "array" => {
            to("List", "a list is `List<T>`: `List<String>`")
        }
        "Dictionary" | "Dict" | "dict" | "HashMap" | "MutableMap" | "Record" | "Object" => {
            to("Map", "a map is `Map<K, V>`: `Map<String, Int>`")
        }
        "HashSet" | "MutableSet" => to("Set", "a set is `Set<T>`"),
        "number" | "Number" => say(
            "Int",
            "`Int` is a whole number; `Float` is one with a fraction",
        ),
        "int" | "Integer" | "Long" | "i32" | "i64" | "Int32" | "Int64" => {
            to("Int", "`Int` is a whole number")
        }
        "Double" | "double" | "float" | "f64" | "f32" | "CGFloat" | "Float64" => {
            to("Float", "`Float` is a number with a fraction")
        }
        "boolean" | "bool" | "Boolean" => to("Bool", "`Bool` is `true` or `false`"),
        "string" | "str" | "Str" | "Character" | "Char" | "char" => {
            to("String", "`String` is text, one character or many")
        }
        "Void" | "void" | "Unit" | "Nothing" | "None" | "undefined" => say(
            "",
            "a function with no result leaves out `->`: `fn save() { ... }`",
        ),
        "Any" | "any" | "AnyObject" | "dynamic" | "unknown" => say(
            "",
            "Twila has no type that holds anything: name the type, or make an `enum` with a case for each kind",
        ),
        "Optional" | "Maybe" | "Option" | "Nullable" => {
            say("?", "an optional is the type with `?` after it: `String?`")
        }
        "Promise" | "Future" | "Deferred" => say(
            "async",
            "a function that takes time is marked `async`: `fn load() async -> User`, and called with `await`",
        ),
        _ => return None,
    })
}

/// Where an argument named the way another framework names it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgTo {
    /// The same value under Twila's name: `spacing: 8` is `gap: 8`.
    Named(&'static str),
    /// The first argument, written without a name: `Image(url: x)` is
    /// `Image(x)`.
    First,
    /// The `{ }` block after the call: `Button("Save", onClick: { ... })`.
    Block,
    /// `enabled:`, the other way round: `disabled: x` is `enabled: !x`.
    NotEnabled,
    /// No argument says it; the note does.
    Nothing,
}

/// An argument from another framework: `onClick:`, `spacing:`, `font:`.
/// `view` is the view or function it's given to.
pub fn argument(view: &str, name: &str) -> Option<(ArgTo, &'static str)> {
    use ArgTo::*;
    Some(match name {
        "onClick" | "onPress" | "onPressed" | "onTap" | "onTapGesture" | "clicked" | "handler"
        | "callback"
            if view == "Button" =>
        {
            (
                Block,
                "a button's action goes in a `{ }` block after it: `Button(\"Save\") { save() }`",
            )
        }
        "onClick" | "onPress" | "onPressed" | "onTap" | "onTapGesture" => (
            Nothing,
            "to make it tappable, put it in a `component` with `on tap { ... }`, or use a `Button`",
        ),
        "spacing" | "space" | "itemSpacing" => (Named("gap"), "`gap:` is the room between views"),
        "foregroundColor" | "textColor" | "foreground" | "tint" | "tintColor" | "colour"
        | "fontColor" => (
            Named("color"),
            "`color:` takes a theme color: `color: .primary`",
        ),
        "backgroundColor" | "bg" | "backgroundColour" => (
            Named("background"),
            "`background:` takes a theme color: `background: .surface`",
        ),
        "font" | "textStyle" | "typography" | "variant" => (
            Named("style"),
            "text looks come from the theme: `style: .title`, with `text title = 28 bold` in `theme { }`",
        ),
        "fontSize" | "size" | "fontWeight" | "bold" | "weight" if view == "Text" => (
            Nothing,
            "text sizes and weights come from the theme: `style: .title`, with `text title = 28 bold` in `theme { }`",
        ),
        "cornerRadius" | "borderRadius" | "rounded" => {
            (Named("radius"), "`radius:` rounds the corners")
        }
        "flex" | "flexGrow" | "layoutWeight" => {
            (Named("grow"), "`grow: 1` takes the room left over")
        }
        "margin" => (
            Named("padding"),
            "Twila has no margins: give the parent `gap:`, or this view `padding:`",
        ),
        "paddingHorizontal" | "paddingVertical" | "paddingTop" | "paddingBottom"
        | "paddingLeft" | "paddingRight" | "paddingStart" | "paddingEnd" | "marginTop"
        | "marginBottom" | "marginHorizontal" | "marginVertical" => (
            Named("padding"),
            "`padding:` is the same all round; for room on one side, put a `Spacer(height: 8)` there",
        ),
        "disabled" | "isDisabled" => (NotEnabled, "Twila says it the other way: `enabled: false`"),
        "hidden" | "isHidden" | "visible" | "isVisible" | "display" => (
            Nothing,
            "to show a view only sometimes, put it in an `if`: `if shown { Text(\"Hi\") }`",
        ),
        "isOn" | "checked" | "isChecked" if view == "Toggle" => {
            (Named("on"), "`Toggle(\"Wi-Fi\", on: $wifi)` binds with `$`")
        }
        "value" | "onChangeText" | "onValueChange" | "binding"
            if view == "TextField" || view == "TextArea" =>
        {
            (
                Named("text"),
                "`TextField(\"Name\", text: $name)` binds with `$`",
            )
        }
        "placeholder" | "hint" | "label" | "hintText"
            if view == "TextField" || view == "TextArea" =>
        {
            (
                First,
                "the placeholder is its first argument: `TextField(\"Name\", text: $name)`",
            )
        }
        "url" | "uri" | "src" | "source" | "imageUrl" | "systemName" | "name"
            if matches!(view, "Image" | "Video" | "WebView" | "Icon" | "Lottie") =>
        {
            (
                First,
                "what it shows is its first argument: `Image(\"https://...\")`",
            )
        }
        "text" | "title" | "label" | "content" | "children" | "value"
            if matches!(view, "Text" | "Button" | "Badge") =>
        {
            (First, "the words are its first argument: `Text(\"Hello\")`")
        }
        "onAppear" | "onMount" | "componentDidMount" | "initState" | "LaunchedEffect" => (
            Nothing,
            "a screen or component runs `on appear { ... }` when it shows",
        ),
        "onDisappear" | "onUnmount" => (
            Nothing,
            "a screen or component runs `on disappear { ... }` when it goes",
        ),
        "onChange" => (
            Nothing,
            "a screen or component reacts with `on change(name) { ... }`",
        ),
        "icon" | "systemImage" | "leadingIcon" | "startIcon" if view == "Button" => (
            Nothing,
            "a button's label is words; for an icon, make a `component` with an `Icon` and `on tap { ... }`",
        ),
        "keyboardType" | "inputType" => (Named("keyboard"), "`keyboard: .email`"),
        "secureTextEntry" | "obscureText" | "isSecure" | "password" => {
            (Named("secure"), "`secure: true` hides what's typed")
        }
        "textContentType" | "autoComplete" | "autocomplete" | "autofillHints" => (
            Named("autofill"),
            "`autofill: .email` lets the phone fill it in",
        ),
        "onSubmit" | "onSubmitted" | "onSubmitEditing" | "onDone" => {
            (Named("submit"), "`submit: { ... }` runs on the return key")
        }
        "maxLines" | "numberOfLines" | "lineLimit" => (Named("lines"), "`lines: 2`"),
        "alignment" | "alignItems" | "horizontalAlignment" => (Named("align"), "`align: .center`"),
        "justifyContent" | "verticalArrangement" | "mainAxisAlignment" => {
            (Named("justify"), "`justify: .center`")
        }
        "contentMode" | "resizeMode" | "objectFit" | "contentScale" => (
            Named("fit"),
            "`fit: .contain` shows all of it; `.cover` fills and crops",
        ),
        "accessibilityLabel" | "contentDescription" | "ariaLabel" | "alt" if view == "Image" => (
            Named("description"),
            "`description:` is what a screen reader says",
        ),
        "accessibilityLabel" | "contentDescription" | "ariaLabel" | "alt" | "semanticsLabel" => {
            (Named("says"), "`says:` is what a screen reader says")
        }
        "accessibilityHint" => (Named("hint"), "`hint:` is read after a pause"),
        "key" | "id" | "keyExtractor" => (
            Nothing,
            "rows are keyed by their item's `id` field by themselves",
        ),
        _ => return None,
    })
}

/// What a value is, for [`member`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    List,
    Text,
    Number,
    Map,
    /// What `launch` gives in a test.
    App,
}

/// A method or field from another language: `items.length`, `s.toInt()`.
pub fn member(on: On, name: &str) -> Option<Idiom> {
    use On::*;
    Some(match (on, name) {
        (App, "type" | "typeText" | "fill" | "enterText" | "input" | "setText" | "write") => say(
            "enter",
            "`shop.enter(\"Bread\", into: \"New item\")` types into the field with that placeholder",
        ),
        (App, "click" | "press" | "tapButton" | "tapOn") => {
            to("tap", "`shop.tap(\"Buy\")` taps what shows that text")
        }
        (App, "shows" | "contains" | "hasText" | "has" | "exists" | "find" | "text") => to(
            "sees",
            "`expect(shop.sees(\"Paid\"))` checks that the screen shows it",
        ),
        (App, "back" | "pop" | "pressBack") => {
            to("goBack", "`shop.goBack()` goes back as the person would")
        }
        (App, "waitUntil" | "waitForText" | "expectText") => say(
            "waitFor",
            "`shop.waitFor(text: \"Paid\")` waits until the screen shows it",
        ),
        (List | Text | Map, "length" | "size" | "len" | "Count") => {
            to("count", "`.count` is how many there are")
        }
        (List, "push" | "add" | "pushBack" | "addLast") => {
            to("append", "`items.append(x)` adds one at the end")
        }
        (List, "addAll" | "extend" | "concat" | "appendAll" | "plus") => say(
            "+=",
            "`items += more` adds a list at the end; `a + b` makes a new one",
        ),
        (List, "forEach" | "each" | "onEach") => say("for", "write `for item in items { ... }`"),
        (List, "removeAll" | "removeIf" | "filterInPlace" | "removeAllWhere") => to(
            "removeWhere",
            "`items.removeWhere { it.done }`; `items.clear()` takes them all",
        ),
        (List, "firstWhere" | "firstOrNull" | "first" | "find") => to(
            "find",
            "`items.find { it.done }` is the first that fits, or `none`",
        ),
        (List, "lastWhere" | "lastOrNull") => say(
            "filter",
            "`items.filter { it.done }.last` is the last that fits, or `none`",
        ),
        (List, "some" | "anyMatch" | "exists" | "containsWhere") => {
            to("any", "`items.any { it.done }` says whether one fits")
        }
        (List, "every" | "allMatch" | "allSatisfy") => {
            to("all", "`items.all { it.done }` says whether all fit")
        }
        (List, "reverse" | "asReversed") => to("reversed", "`items.reversed()` is the last first"),
        (List, "prefix" | "limit" | "slice" | "takeFirst") => {
            to("take", "`items.take(3)` is the first three")
        }
        (List, "sortedBy" | "sortBy" | "sortedWith") => to(
            "sorted",
            "`items.sorted(by: .date)` gives them in order; add `.reversed()` for the other way",
        ),
        (List, "sort") => say(
            "sorted",
            "lists aren't sorted in place: `items = items.sorted(by: .date)`",
        ),
        (List, "isNotEmpty" | "isNotEmpty()" | "nonEmpty") => {
            say("!isEmpty", "write `!items.isEmpty`")
        }
        (List, "fold" | "foldLeft" | "inject" | "aggregate") => to(
            "reduce",
            "`items.reduce(0) { total, x in total + x.count }`; `items.sum(.price)` adds them up",
        ),
        (List, "maxBy" | "maxOf" | "maxWith" | "maxByOrNull" | "maxOrNull") => to(
            "max",
            "`items.max(by: .price)` is the largest, or `none` for an empty list",
        ),
        (List, "minBy" | "minOf" | "minWith" | "minByOrNull" | "minOrNull") => to(
            "min",
            "`items.min(by: .price)` is the smallest, or `none` for an empty list",
        ),
        (List, "flatten" | "flatMapped" | "concatMap" | "selectMany" | "flat") => to(
            "flatMap",
            "`orders.flatMap { it.lines }` is each item's list, one after another",
        ),
        (List, "compactMap" | "mapNotNull" | "filterMap") => say(
            "for",
            "build it in a `for` loop: `var out: List<T> = []`, then `out.append(...)` for each value that isn't `none`",
        ),
        (List, "firstIndex" | "index" | "position" | "lastIndexOf") => to(
            "indexOf",
            "`items.indexOf(x)` is where `x` first is, or `none`",
        ),
        (List, "enumerated" | "indices" | "withIndex" | "entries") => say(
            "for",
            "a loop with two names gives each place and item: `for i, item in items { }`",
        ),
        (List, "findIndex" | "indexWhere") => say(
            "for",
            "loop over the places: `for i, item in items { if item.done { ... } }`",
        ),
        (List, "distinct" | "uniq" | "uniqued" | "removeDuplicates") => to(
            "unique",
            "`items.unique()` keeps each once, where it first shows up",
        ),
        (List, "groupBy" | "zip" | "chunked") => say(
            "for",
            "build it in a `for` loop with a `var` (`groups[key] = (groups[key] ?? []) + [x]`)",
        ),
        (List, "toList" | "toArray" | "toMutableList" | "copy") => say(
            "",
            "it's already a list, and copies are cheap: `let copy = items`",
        ),
        (Text, "replace" | "replaceAll" | "replacingOccurrences") => to(
            "replacing",
            "`text.replacing(\"a\", with: \"b\")` replaces every one",
        ),
        (Text, "toUpperCase" | "uppercased" | "upper" | "toUpper") => {
            to("uppercase", "`text.uppercase()`")
        }
        (Text, "toLowerCase" | "lowercased" | "lower" | "toLower") => {
            to("lowercase", "`text.lowercase()`")
        }
        (Text, "trimmed" | "strip" | "trimmingCharacters" | "trimEnd" | "trimStart") => {
            to("trim", "`text.trim()` takes spaces off both ends")
        }
        (Text, "includes" | "has") => to("contains", "`text.contains(\"x\")`"),
        (Text, "hasPrefix" | "startWith") => to("startsWith", "`text.startsWith(\"x\")`"),
        (Text, "hasSuffix" | "endWith") => to("endsWith", "`text.endsWith(\"x\")`"),
        (Text, "toInt" | "toInteger" | "toIntOrNull" | "parseInt") => say(
            "Int.parse",
            "`Int.parse(text) catch { 0 }` reads a whole number, with a value for when it isn't one",
        ),
        (Text, "toDouble" | "toFloat" | "toDoubleOrNull" | "parseFloat") => say(
            "Float.parse",
            "`Float.parse(text) catch { 0 }` reads a number, with a value for when it isn't one",
        ),
        (Text, "isBlank" | "isEmptyOrBlank") => say("isEmpty", "write `text.trim().isEmpty`"),
        (Text, "isNotEmpty" | "isNotBlank") => say("!isEmpty", "write `!text.trim().isEmpty`"),
        (
            Text,
            "substring" | "slice" | "prefix" | "suffix" | "charAt" | "dropFirst" | "dropLast"
            | "take",
        ) => say(
            "split",
            "text has no index ranges: `split`, `startsWith`, `replacing` and `contains` cover most uses",
        ),
        (Text, "toString" | "description" | "string") => say("", "it's already text"),
        (Text, "capitalized" | "capitalize" | "titlecase") => say(
            "uppercase",
            "there's no `capitalized`; `uppercase()` and `lowercase()` change all of it",
        ),
        (Number, "toString" | "description" | "toStr" | "string") => say(
            "{x}",
            "put it in text: `\"{count}\"`, or `count.format()` to group digits for people",
        ),
        (Number, "toInt" | "toInteger" | "truncate" | "toLong") => say(
            "round",
            "`x.round()`, `x.floor()` or `x.ceil()` make a whole number",
        ),
        (Number, "toDouble" | "double") => to("toFloat", "`n.toFloat()`"),
        (Map, "put" | "setValue" | "updateValue" | "insert") => {
            to("set", "`map[key] = value`, or `map.set(key: k, value: v)`")
        }
        (Map, "containsKey" | "has" | "hasKey") => say("[key]", "write `map[key] != none`"),
        (Map, "getOrDefault" | "getOrElse") => say("??", "write `map[key] ?? fallback`"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swiftui_and_react_names_point_at_twila() {
        assert_eq!(view("VStack").unwrap().twila, "Column");
        assert_eq!(view("HStack").unwrap().twila, "Row");
        assert_eq!(view("FlatList").unwrap().twila, "List");
        assert!(!view("ForEach").unwrap().rename);
        assert_eq!(value("print").unwrap().twila, "log");
        assert_eq!(value("nil").unwrap().twila, "none");
        assert_eq!(
            argument("Button", "onClick"),
            Some((ArgTo::Block, argument("Button", "onClick").unwrap().1))
        );
        assert_eq!(
            argument("Column", "spacing").unwrap().0,
            ArgTo::Named("gap")
        );
        assert_eq!(member(On::List, "length").unwrap().twila, "count");
        assert_eq!(member(On::Text, "replace").unwrap().twila, "replacing");
        assert!(member(On::List, "count").is_none());
        assert!(view("Column").is_none());
    }
}
