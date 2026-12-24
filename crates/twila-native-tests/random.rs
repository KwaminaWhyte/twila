//! Random programs, the same ones on every build: functions of numbers,
//! texts, lists and records with loops and branches, for `tests.rs` to run on
//! both backends. The release generator works out how Rust holds each value
//! (ADR-068); a mistake there gives a wrong answer without a word.

use std::fmt::Write;

const PRELUDE: &str = r#"type TooBig {
  n: Int
}

type Spot {
  n: Int
  x: Float
  on: Bool
}

fn small(n: Int) -> Int ! TooBig {
  if n > 9 {
    throw TooBig(n: n)
  }
  return n
}

fn makeSpot(n: Int, x: Float) -> Spot {
  Spot(n: n, x: x, on: n > 1)
}
"#;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ty {
    Int,
    Float,
    Bool,
    Text,
    Ints,
    Spot,
}

const ALL: [Ty; 6] = [Ty::Int, Ty::Float, Ty::Bool, Ty::Text, Ty::Ints, Ty::Spot];

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Int => "Int",
            Ty::Float => "Float",
            Ty::Bool => "Bool",
            Ty::Text => "String",
            Ty::Ints => "List<Int>",
            Ty::Spot => "Spot",
        }
    }
}

struct Var {
    name: String,
    ty: Ty,
    changes: bool,
}

struct Writer {
    seed: u64,
    out: String,
    vars: Vec<Var>,
    names: usize,
    /// Functions written so far take `(Int, Int, Float, Bool)` and give this;
    /// with how many calls one makes, all told.
    fns: Vec<(Ty, usize)>,
    calls: usize,
    loops: usize,
}

pub fn program(functions: usize, seed: u64) -> String {
    let mut w = Writer {
        seed,
        out: PRELUDE.into(),
        vars: Vec::new(),
        names: 0,
        fns: Vec::new(),
        calls: 0,
        loops: 0,
    };
    for i in 0..functions {
        let ty = ALL[w.pick(ALL.len())];
        w.calls = 1;
        w.function(i, ty);
        w.fns.push((ty, w.calls));
    }
    w.out
        .push_str("\napp Random {\n  view {\n    Text(\"random\")\n  }\n}\n");
    w.out
}

impl Writer {
    /// A number under `n` (splitmix64).
    fn pick(&mut self, n: usize) -> usize {
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn one(&mut self, of: &[&str]) -> String {
        of[self.pick(of.len())].to_string()
    }

    fn line(&mut self, depth: usize, s: &str) {
        let _ = writeln!(self.out, "{}{s}", "  ".repeat(depth));
    }

    fn function(&mut self, i: usize, ty: Ty) {
        self.vars = [
            ("a", Ty::Int),
            ("b", Ty::Int),
            ("x", Ty::Float),
            ("p", Ty::Bool),
        ]
        .map(|(n, ty)| Var {
            name: n.into(),
            ty,
            changes: false,
        })
        .into();
        self.names = 0;
        let _ = writeln!(
            self.out,
            "\nfn r{i}(a: Int, b: Int, x: Float, p: Bool) -> {} {{",
            ty.name()
        );
        // Something of each kind to work on.
        for t in ALL {
            let v = self.expr(t, 1);
            self.declare(1, t, true, &v);
        }
        for _ in 0..3 + self.pick(4) {
            self.statement(1, ty, 3);
        }
        let v = self.expr(ty, 2);
        self.line(1, &format!("return {v}"));
        self.line(0, "}");
    }

    fn declare(&mut self, depth: usize, ty: Ty, changes: bool, v: &str) {
        self.names += 1;
        let name = format!("v{}", self.names);
        let word = if changes { "var" } else { "let" };
        self.line(depth, &format!("{word} {name}: {} = {v}", ty.name()));
        self.vars.push(Var { name, ty, changes });
    }

    /// A variable of the type, or `None` when there's none (that changes).
    fn var(&mut self, ty: Ty, changes: bool) -> Option<String> {
        let of: Vec<String> = (self.vars.iter())
            .filter(|v| v.ty == ty && (v.changes || !changes))
            .map(|v| v.name.clone())
            .collect();
        (!of.is_empty()).then(|| of[self.pick(of.len())].clone())
    }

    fn block(&mut self, depth: usize, ret: Ty, left: usize) {
        let vars = self.vars.len();
        for _ in 0..1 + self.pick(3) {
            self.statement(depth, ret, left);
        }
        self.vars.truncate(vars);
    }

    fn statement(&mut self, depth: usize, ret: Ty, left: usize) {
        let kind = if left == 0 {
            self.pick(9)
        } else {
            self.pick(16)
        };
        match kind {
            0 | 1 => {
                let ty = ALL[self.pick(ALL.len())];
                let v = self.expr(ty, 2);
                let changes = self.pick(2) == 0;
                self.declare(depth, ty, changes, &v);
            }
            2 | 3 => {
                let ty = ALL[self.pick(ALL.len())];
                let v = self.expr(ty, 2);
                if let Some(name) = self.var(ty, true) {
                    self.line(depth, &format!("{name} = {v}"));
                }
            }
            4 | 5 => {
                let ty = [Ty::Int, Ty::Float][self.pick(2)];
                let v = self.expr(ty, 1);
                let op = match ty {
                    Ty::Int => self.one(&["+=", "-="]),
                    _ => self.one(&["+=", "-=", "*=", "/="]),
                };
                if let Some(name) = self.var(ty, true) {
                    self.line(depth, &format!("{name} {op} {v}"));
                }
            }
            6 => {
                let v = self.expr(Ty::Int, 1);
                if let Some(name) = self.var(Ty::Ints, true) {
                    // A loop over the list may be what appends to it.
                    self.line(
                        depth,
                        &format!("if {name}.count < 30 {{ {name}.append({v}) }}"),
                    );
                }
            }
            7 => {
                let v = self.expr(Ty::Int, 1);
                if let Some(name) = self.var(Ty::Ints, true) {
                    let i = self.one(&["0", "a", "b", "1"]);
                    let op = self.one(&["=", "+="]);
                    let change = format!("{name}[{i}] {op} {v}");
                    if self.pick(12) == 0 {
                        self.line(depth, &change);
                    } else {
                        let fits = format!("{i} >= 0 && {i} < {name}.count");
                        self.line(depth, &format!("if {fits} {{ {change} }}"));
                    }
                }
            }
            8 => {
                let (field, ty) =
                    [("n", Ty::Int), ("x", Ty::Float), ("on", Ty::Bool)][self.pick(3)];
                let v = self.expr(ty, 1);
                if let Some(name) = self.var(Ty::Spot, true) {
                    self.line(depth, &format!("{name}.{field} = {v}"));
                }
            }
            9..=11 => {
                let c = self.expr(Ty::Bool, 2);
                self.line(depth, &format!("if {c} {{"));
                self.block(depth + 1, ret, left - 1);
                if self.loops > 0 && self.pick(3) == 0 {
                    let word = self.one(&["break", "continue"]);
                    self.line(depth + 1, &word);
                } else if self.pick(6) == 0 {
                    let v = self.expr(ret, 1);
                    self.line(depth + 1, &format!("return {v}"));
                }
                if self.pick(2) == 0 {
                    self.line(depth, "} else {");
                    self.block(depth + 1, ret, left - 1);
                }
                self.line(depth, "}");
            }
            12 | 13 => {
                self.names += 1;
                let name = format!("v{}", self.names);
                let over = match self.pick(4) {
                    0 => self.expr(Ty::Ints, 1),
                    1 => "0..3".into(),
                    2 => "a..<b.min(a.min(1000) + 4)".into(),
                    _ => "0..<4".into(),
                };
                self.line(depth, &format!("for {name} in {over} {{"));
                self.vars.push(Var {
                    name,
                    ty: Ty::Int,
                    changes: false,
                });
                self.loops += 1;
                self.block(depth + 1, ret, left - 1);
                self.loops -= 1;
                self.vars.pop();
                self.line(depth, "}");
            }
            _ => {
                self.names += 1;
                let name = format!("v{}", self.names);
                let c = self.expr(Ty::Bool, 1);
                self.line(depth, &format!("var {name} = 0"));
                self.line(
                    depth,
                    &format!("while {name} < 5 && ({c} || {name} < 2) {{"),
                );
                self.line(depth + 1, &format!("{name} += 1"));
                self.loops += 1;
                self.block(depth + 1, ret, left - 1);
                self.loops -= 1;
                self.line(depth, "}");
            }
        }
    }

    fn expr(&mut self, ty: Ty, left: usize) -> String {
        if left == 0 || self.pick(5) == 0 {
            if self.pick(3) > 0
                && let Some(v) = self.var(ty, false)
            {
                return v;
            }
            return match ty {
                Ty::Int if self.pick(150) == 0 => "9223372036854775807".into(),
                Ty::Int => self.one(&["0", "1", "2", "7", "-3"]),
                Ty::Float => self.one(&["0.0", "1.5", "-2.25", "0.1", "1000000.0"]),
                Ty::Bool => self.one(&["true", "false"]),
                Ty::Text => self.one(&["\"\"", "\"a\"", "\"two words\""]),
                Ty::Ints => self.one(&["[1, 2, 3]", "[5]", "[0, -1]"]),
                Ty::Spot => "Spot(n: 1, x: 0.5, on: true)".into(),
            };
        }
        let left = left - 1;
        // Of any type: a branch, or a function written before this one.
        match self.pick(9) {
            2 if matches!(ty, Ty::Int | Ty::Float) => {
                return format!("(-({}))", self.expr(ty, left));
            }
            0 => {
                let c = self.expr(Ty::Bool, left);
                let (t, f) = (self.expr(ty, left), self.expr(ty, left));
                return format!("(if {c} {{ {t} }} else {{ {f} }})");
            }
            1 => {
                let of: Vec<usize> = (0..self.fns.len())
                    .filter(|i| self.fns[*i].0 == ty && self.calls + self.fns[*i].1 < 30)
                    .collect();
                // Not in a loop: they have loops of their own.
                if self.loops == 0 && !of.is_empty() {
                    let f = of[self.pick(of.len())];
                    self.calls += self.fns[f].1;
                    let (a, b) = (self.expr(Ty::Int, left), self.expr(Ty::Int, left));
                    let (x, p) = (self.expr(Ty::Float, left), self.expr(Ty::Bool, left));
                    return format!("r{f}({a}, b: {b}, x: {x}, p: {p})");
                }
            }
            _ => {}
        }
        match ty {
            Ty::Int => match self.pick(10) {
                0..=4 => {
                    let (a, b) = (self.expr(ty, left), self.expr(ty, left));
                    match self.pick(40) {
                        0 => format!("({a} / {b})"),
                        1..=9 => format!("({a} / 3)"),
                        10..=18 => format!("({a} % 5)"),
                        19..=22 => format!("({a} % 100 * ({b} % 100))"),
                        n => format!("({a} {} {b})", if n % 2 == 0 { "+" } else { "-" }),
                    }
                }
                5 => {
                    let a = self.expr(ty, left);
                    let b = self.expr(ty, left);
                    let m = self.one(&["min", "max"]);
                    format!("({a}).{m}({b})")
                }
                6 => {
                    let l = self.expr(Ty::Ints, left);
                    let k = self.one(&["1", "a", "b"]);
                    let c = self.one(&["it * K", "it + K", "it - 1"]).replace('K', &k);
                    format!("({l}).sum {{ {c} }}")
                }
                7 => {
                    let l = self.expr(Ty::Ints, left);
                    let m = self.one(&["first", "last"]);
                    let or = self.expr(ty, left);
                    format!("(({l}).{m} ?? {or})")
                }
                8 => {
                    let a = self.expr(ty, left);
                    format!("(small({a}) catch {{ -1 }})")
                }
                _ => {
                    let x = self.expr(Ty::Float, left);
                    let m = self.one(&["round", "floor", "ceil"]);
                    match self.pick(12) {
                        0 => format!("({x}).{m}()"),
                        _ => format!("(({x}).sin() * 50.0).{m}()"),
                    }
                }
            },
            Ty::Float => match self.pick(6) {
                0..=2 => {
                    let (a, b) = (self.expr(ty, left), self.expr(ty, left));
                    let op = self.one(&["+", "-", "*", "/"]);
                    format!("({a} {op} {b})")
                }
                3 => format!("({}).toFloat()", self.expr(Ty::Int, left)),
                4 => format!("({}).x", self.expr(Ty::Spot, left)),
                _ => {
                    let a = self.expr(ty, left);
                    let m = self.one(&["abs", "sqrt", "sin", "cos"]);
                    format!("({a}).{m}()")
                }
            },
            Ty::Bool => match self.pick(8) {
                0..=2 => {
                    let of = [Ty::Int, Ty::Float, Ty::Int, Ty::Text][self.pick(4)];
                    let (a, b) = (self.expr(of, left), self.expr(of, left));
                    let op = self.one(&["<", "<=", ">", ">=", "==", "!="]);
                    format!("({a} {op} {b})")
                }
                3 | 4 => {
                    let (a, b) = (self.expr(ty, left), self.expr(ty, left));
                    let op = self.one(&["&&", "||"]);
                    format!("({a} {op} {b})")
                }
                5 => format!("!({})", self.expr(ty, left)),
                6 => {
                    let l = self.expr(Ty::Ints, left);
                    let k = self.one(&["1", "a", "b"]);
                    let m = self.one(&["any", "all"]);
                    format!("({l}).{m} {{ it > {k} }}")
                }
                _ => format!("({}).on", self.expr(Ty::Spot, left)),
            },
            Ty::Text => {
                let of = ALL[self.pick(4)];
                let (a, b) = (self.expr(of, 0), self.expr(ty, 0));
                let (a, b) = (a.replace('"', "'"), b.replace('"', "'"));
                // No quotes inside a text's braces: names and numbers only.
                if a.contains('\'') || b.contains('\'') {
                    return self.expr(ty, 0);
                }
                // `v = "{v}/{v}"` in a loop would fill the memory.
                let a = if of == Ty::Text {
                    format!("{a}.take(9)")
                } else {
                    a
                };
                format!("\"{{{a}}}/{{{b}.take(9)}}\"")
            }
            Ty::Ints => {
                let l = self.expr(ty, left);
                let k = self.one(&["1", "a", "b"]);
                match self.pick(4) {
                    0 => format!("({l}).map {{ it % 5 + {k} }}"),
                    1 => format!("({l}).filter {{ it != {k} }}"),
                    2 => format!("(({l}).take(20) + [{k}])"),
                    _ => format!("({l}).sorted(by: {{ it }})"),
                }
            }
            Ty::Spot => {
                let (n, x) = (self.expr(Ty::Int, left), self.expr(Ty::Float, left));
                format!("makeSpot({n}, x: {x})")
            }
        }
    }
}
