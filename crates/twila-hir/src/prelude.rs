//! Names every file can use without `use`, and the standard-library modules.
//! Sources: docs/02 §1 (types), §12 (views), §13 (games), docs/03 §1 (stdlib).
//! This table moves to `twila-std` once the standard library exists.

#[derive(Debug, PartialEq, Eq)]
pub struct Builtin {
    pub name: &'static str,
    pub kind: BuiltinKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinKind {
    Type,
    View,
    /// Both: `List<T>` is a type and `List(items) { ... }` a view;
    /// `Map<K, V>` and `Map(center: $here)` too.
    TypeAndView,
    Function,
    Value,
}

impl Builtin {
    pub fn is_type(&self) -> bool {
        matches!(self.kind, BuiltinKind::Type | BuiltinKind::TypeAndView)
    }
    pub fn is_view(&self) -> bool {
        matches!(self.kind, BuiltinKind::View | BuiltinKind::TypeAndView)
    }
}

/// Where a name can be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Only {
    Everywhere,
    /// Inside a `game`.
    Games,
    /// Inside a `test`.
    Tests,
}

macro_rules! builtins {
    ($($name:literal $kind:ident $only:ident),* $(,)?) => {
        pub static PRELUDE: &[(Builtin, Only)] = &[
            $((Builtin { name: $name, kind: BuiltinKind::$kind }, Only::$only)),*
        ];
    };
}

builtins! {
    // docs/02 §1
    "Int" Type Everywhere, "Float" Type Everywhere, "Bool" Type Everywhere,
    "String" Type Everywhere, "Id" Type Everywhere, "Date" Type Everywhere,
    "Duration" Type Everywhere, "Money" Type Everywhere, "Color" Type Everywhere,
    "ParseError" Type Everywhere,
    "Point" Type Everywhere, "Range" Type Everywhere, "List" TypeAndView Everywhere,
    "Map" TypeAndView Everywhere, "Set" Type Everywhere,
    "Location" Type Everywhere, "Pin" Type Everywhere, "Region" Type Everywhere,
    // docs/02 §12 built-in views
    "Column" View Everywhere, "Row" View Everywhere, "Stack" View Everywhere,
    "Grid" View Everywhere, "Scroll" View Everywhere, "Spacer" View Everywhere,
    "Divider" View Everywhere, "Text" View Everywhere, "RichText" View Everywhere, "Image" View Everywhere,
    "Icon" View Everywhere, "Spinner" View Everywhere, "Progress" View Everywhere,
    "Badge" View Everywhere, "Link" TypeAndView Everywhere, "Skeleton" View Everywhere, "WebView" View Everywhere, "Video" View Everywhere, "Lottie" View Everywhere, "Chart" View Everywhere, "QRCode" View Everywhere, "Path" View Everywhere, "CameraView" View Everywhere,
    "Banner" View Everywhere, "Button" View Everywhere, "TextField" View Everywhere,
    "TextArea" View Everywhere, "Toggle" View Everywhere, "Checkbox" View Everywhere,
    "Slider" View Everywhere, "Stepper" View Everywhere, "Picker" View Everywhere, "DatePicker" View Everywhere,
    "Screen" View Everywhere, "Tabs" View Everywhere, "Sheet" View Everywhere,
    "Alert" View Everywhere, "Menu" View Everywhere, "Canvas" View Everywhere,
    "Tab" View Everywhere, "Widget" View Everywhere,
    // docs/02 §13 games
    "Sprite" Type Everywhere, "Shape" Type Everywhere, "Particles" Type Everywhere,
    "Timer" Type Everywhere, "Sound" Type Everywhere, "Background" View Everywhere,
    "random" Function Everywhere, "animate" Function Everywhere, "gradient" Function Everywhere,
    "toast" Function Everywhere, "confirm" Function Everywhere, "plural" Function Everywhere, "log" Function Everywhere,
    "track" Function Everywhere,
    "input" Value Games,
    // docs/02 §14 native modules the phone answers (ADR-017)
    "Haptics" Type Everywhere, "Share" Type Everywhere, "Camera" Type Everywhere,
    "Notifications" Type Everywhere, "Biometrics" Type Everywhere, "Biometry" Type Everywhere,
    "Permissions" Type Everywhere, "Clipboard" Type Everywhere, "Phone" Type Everywhere,
    "Store" Type Everywhere,
    // ADR-036 purchases, contacts and calendar
    "Product" Type Everywhere, "Purchase" Type Everywhere, "PurchaseStatus" Type Everywhere,
    "Transaction" Type Everywhere, "Contacts" Type Everywhere, "Contact" Type Everywhere,
    "Calendar" Type Everywhere,
    // ADR-058 pictures, the calendar's events and places by name
    "Picture" Type Everywhere, "CalendarEvent" Type Everywhere, "PlaceName" Type Everywhere,
    "Store" Type Everywhere, "Photos" Type Everywhere, "Media" Type Everywhere,
    "Scanner" Type Everywhere, "CodeKind" Type Everywhere, "Audio" Type Everywhere,
    "Auth" Type Everywhere, "Credential" Type Everywhere, "AuthError" Type Everywhere,
    // ADR-044 eSIMs and visits
    "ESim" Type Everywhere, "ESimInstall" Type Everywhere, "Visit" Type Everywhere,
    // ADR-059 stops, ADR-060 the person's own look
    "Stop" Type Everywhere, "Appearance" Type Everywhere, "AppearanceMode" Type Everywhere,
    // ADR-045 widgets and Live Activities
    "Widgets" Type Everywhere, "WidgetSize" Type Everywhere, "LiveActivity" Type Everywhere,
    // ADR-043 hosted checkout and wallets
    "Browser" Type Everywhere, "Pay" Type Everywhere, "WalletPayment" Type Everywhere,
    "PayError" Type Everywhere, "PayOutcome" Type Everywhere,
    // ADR-056 Bluetooth Low Energy
    "Bluetooth" Type Everywhere, "BluetoothDevice" Type Everywhere,
    "BluetoothReading" Type Everywhere, "BluetoothError" Type Everywhere,
    // docs/05 §4 tests
    "launch" Function Tests, "expect" Function Tests, "forAll" Function Tests,
}

pub struct StdModule {
    pub name: &'static str,
    /// Exported types and constructors. `use m` brings these in by name;
    /// functions stay behind the module name (`http.get`).
    pub types: &'static [Builtin],
}

macro_rules! types {
    ($($name:literal),*) => {
        &[$(Builtin { name: $name, kind: BuiltinKind::Type }),*]
    };
}

/// docs/03 §1 `twila-std`.
pub static STD: &[StdModule] = &[
    StdModule {
        name: "http",
        types: types![
            "HttpError",
            "Response",
            "Request",
            "HttpClient",
            "Socket",
            "EventStream",
            "Message",
            "Connection"
        ],
    },
    StdModule {
        name: "json",
        types: types!["Json", "JsonError"],
    },
    StdModule {
        name: "storage",
        types: types!["StorageError"],
    },
    StdModule {
        name: "files",
        types: types!["File", "FileError", "FileKind"],
    },
    StdModule {
        name: "time",
        types: types!["Clock"],
    },
    StdModule {
        name: "money",
        types: types!["GHS", "NGN", "KES", "ZAR", "XOF", "USD", "EUR", "GBP"],
    },
    StdModule {
        name: "crypto",
        types: types!["Hash"],
    },
    StdModule {
        name: "env",
        types: types![],
    },
    StdModule {
        name: "flags",
        types: types![],
    },
    StdModule {
        name: "device",
        types: types!["DeviceInfo", "Locale"],
    },
];

pub fn std_module(name: &str) -> Option<&'static StdModule> {
    STD.iter().find(|m| m.name == name)
}

/// Events each kind of declaration can handle (docs/02 §12), and whether the
/// event passes a value (`on tick(dt)`).
pub fn events(kind: crate::hir::UiKind) -> &'static [(&'static str, usize)] {
    use crate::hir::UiKind::*;
    match kind {
        App => &[
            ("appear", 0),
            ("disappear", 0),
            ("resume", 0),
            ("background", 0),
            ("open", 1),
            ("location", 1),
            ("crash", 1),
            ("track", 1),
            ("purchase", 1),
            ("push", 1),
            ("pushToken", 1),
            ("backgroundRefresh", 0),
            ("region", 1),
            ("visit", 1),
            ("stop", 1),
            ("found", 1),
            ("reading", 1),
            ("change", 0),
        ],
        Screen => &[
            ("appear", 0),
            ("disappear", 0),
            ("resume", 0),
            ("background", 0),
            ("location", 1),
            // Bluetooth (ADR-056): a device found, a characteristic's value.
            ("found", 1),
            ("reading", 1),
            ("change", 0),
        ],
        Component => &[
            ("appear", 0),
            ("disappear", 0),
            ("tap", 0),
            ("doubleTap", 0),
            ("longPress", 0),
            ("swipe", 1),
            ("drag", 1),
            ("dragEnd", 1),
            ("pinch", 1),
            ("pinchEnd", 1),
            ("rotate", 1),
            ("rotateEnd", 1),
            ("change", 0),
        ],
        Game => &[
            ("appear", 0),
            ("disappear", 0),
            ("resume", 0),
            ("background", 0),
            ("tick", 1),
            ("change", 0),
        ],
    }
}
