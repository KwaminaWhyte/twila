//! The person's own look (ADR-060): `Appearance.setMode(.dark)` and
//! `Appearance.setColor(.primary, light:, dark:)` change the app's theme
//! while it runs, over what its `theme { }` says.
//!
//! The choice is kept in storage beside stored state and read before the
//! first frame, so a launch never flashes the old colors. A change sends
//! the whole tree fresh, as the phone's own dark mode does; the host hears
//! `appearance.changed` first, to take the new colors before it draws.

use std::rc::Rc;

use twila_vm::Value;

use crate::Runtime;

/// `<mode>` then `<token> <light> [dark]`, a line each.
pub(crate) const KEY: &str = "twila.appearance";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Mode {
    /// As the phone is.
    #[default]
    System,
    Light,
    Dark,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::System => "system",
            Mode::Light => "light",
            Mode::Dark => "dark",
        }
    }

    fn parse(name: &str) -> Mode {
        match name {
            "light" => Mode::Light,
            "dark" => Mode::Dark,
            _ => Mode::System,
        }
    }

    pub(crate) fn dark(self, phone: bool) -> bool {
        match self {
            Mode::System => phone,
            Mode::Light => false,
            Mode::Dark => true,
        }
    }
}

impl Runtime {
    /// At launch, before anything is drawn.
    pub(crate) fn launch_appearance(&mut self) {
        self.read_appearance();
        if self.mode != Mode::System || self.theme.is_changed() {
            self.tell_phone_look();
        }
    }

    /// The look as it was kept; new code (a hot reload) has it too.
    pub(crate) fn read_appearance(&mut self) {
        let kept = self.storage.get(KEY).unwrap_or_default();
        let mut lines = kept.lines();
        self.mode = Mode::parse(lines.next().unwrap_or(""));
        for line in lines {
            let mut w = line.split(' ');
            if let (Some(token), Some(light)) = (w.next(), w.next()) {
                self.theme
                    .change(token, light, w.next().map(str::to_string));
            }
        }
        self.dark = self.mode.dark(self.phone_dark);
    }

    pub(crate) fn appearance_call(
        &mut self,
        name: &str,
        args: &[Value],
    ) -> twila_vm::Result<Value> {
        match name {
            "mode" => return Ok(Value::Token(Rc::from(self.mode.name()))),
            "isDark" => return Ok(Value::Bool(self.dark)),
            "setMode" => {
                let mode = match args.first() {
                    Some(Value::Token(t)) => Mode::parse(t),
                    _ => Mode::System,
                };
                if mode == self.mode {
                    return Ok(Value::Unit);
                }
                self.mode = mode;
            }
            "setColor" => {
                let Some(Value::Token(token)) = args.first() else {
                    return Err(twila_vm::Crash::new(
                        "`Appearance.setColor` takes a theme color's name first, such as `.primary`",
                    ));
                };
                let light = self.hex(args.get(1), false);
                let dark = self.hex(args.get(2), true).or_else(|| {
                    // A theme color for both: its own dark value.
                    matches!(args.get(1), Some(Value::Token(_)))
                        .then(|| self.hex(args.get(1), true))
                        .flatten()
                });
                let Some(light) = light else {
                    return Err(twila_vm::Crash::new(format!(
                        "`Appearance.setColor(.{token}, ...)`: that color isn't in the theme"
                    )));
                };
                if !self.theme.change(token, &light, dark) {
                    return Ok(Value::Unit);
                }
            }
            _ => {
                if self.mode == Mode::System && !self.theme.is_changed() {
                    return Ok(Value::Unit);
                }
                self.mode = Mode::System;
                self.theme.unchange();
            }
        }
        self.dark = self.mode.dark(self.phone_dark);
        let mut kept = self.mode.name().to_string();
        for line in self.theme.changes() {
            kept.push('\n');
            kept.push_str(&line);
        }
        self.storage.set(KEY, kept);
        self.storage.commit();
        self.tell_phone_look();
        self.look_changed = true;
        self.dirty = true;
        Ok(Value::Unit)
    }

    /// A color as `#RRGGBB`: one made with `Color.rgb`, or a theme color
    /// as the theme has it.
    fn hex(&self, v: Option<&Value>, dark: bool) -> Option<String> {
        match v? {
            Value::Color(c) if c.starts_with('#') => Some(c.to_string()),
            Value::Token(t) => self.theme.color(t, dark).map(str::to_string),
            _ => None,
        }
    }

    /// The host takes the colors (`Runtime::palette`) before it applies
    /// the ops of this event.
    fn tell_phone_look(&mut self) {
        if let Some(n) = self.native.as_mut() {
            let args = format!(
                "{{\"mode\":\"{}\",\"dark\":{}}}",
                self.mode.name(),
                self.dark
            );
            n.call(0, "appearance", "changed", &args);
        }
    }
}
