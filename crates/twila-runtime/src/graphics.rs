//! Built-in views the runtime works out for hosts (ADR-042), so every host
//! draws the same thing and tests can check it: a `Chart`'s bar heights
//! and a `QRCode`'s modules.

use std::collections::BTreeMap;

use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};
use twila_ui_proto::Prop;

/// Light modules round a QR code, in modules: what the standard asks, so
/// scanners find its edges.
pub const QUIET_ZONE: usize = 4;

/// What a host draws for a change to `name` on a `kind` of view, worked out
/// from the view's props: a chart's `heights`, a QR code's `modules`.
pub(crate) fn derived(
    kind: &str,
    name: &str,
    props: &BTreeMap<String, Prop>,
) -> Option<(&'static str, Option<Prop>)> {
    match (kind, name) {
        ("Chart", "values") => {
            let values = chart_values(props);
            let h: Vec<String> = heights(&values).iter().map(|h| format!("{h}")).collect();
            Some(("heights", Some(Prop::Str(h.join("\n")))))
        }
        ("QRCode", "value") => {
            let text = match props.get("value") {
                Some(Prop::Str(s)) => s.as_str(),
                _ => "",
            };
            Some(("modules", modules(text).map(Prop::Str)))
        }
        // Its corners and its end are in the line: any of them draws it
        // again.
        ("Path", "points" | "smooth" | "closed") => {
            let on = |k: &str, or: bool| match props.get(k) {
                Some(Prop::Bool(b)) => *b,
                _ => or,
            };
            let d = path(&points(props), on("smooth", true), on("closed", false));
            Some(("d", Some(Prop::Str(d))))
        }
        _ => None,
    }
}

/// A chart's values, from its `values` prop (one per line).
pub(crate) fn chart_values(props: &BTreeMap<String, Prop>) -> Vec<f64> {
    match props.get("values") {
        Some(Prop::Str(s)) if !s.is_empty() => {
            s.lines().map(|l| l.trim().parse().unwrap_or(0.0)).collect()
        }
        _ => Vec::new(),
    }
}

/// A path's points, from its `points` prop ("x y", one per line).
pub fn points(props: &BTreeMap<String, Prop>) -> Vec<(f64, f64)> {
    let Some(Prop::Str(s)) = props.get("points") else {
        return Vec::new();
    };
    s.lines()
        .filter_map(|l| {
            let (x, y) = l.split_once(' ')?;
            let (x, y) = (x.parse::<f64>().ok()?, y.parse::<f64>().ok()?);
            (x.is_finite() && y.is_finite()).then_some((x, y))
        })
        .collect()
}

/// The line through `points` as SVG path commands, which every host reads:
/// `M x y`, `L x y`, `Q cx cy x y` and `Z`, between spaces. A smooth line
/// bends at each point and passes through the middles between them, so ink
/// drawn with a finger has no corners. One point is a dot.
pub fn path(points: &[(f64, f64)], smooth: bool, closed: bool) -> String {
    let n = |x: f64| format!("{}", (x * 100.0).round() / 100.0);
    let at = |(x, y): (f64, f64)| format!("{} {}", n(x), n(y));
    let mid = |a: (f64, f64), b: (f64, f64)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let Some(&first) = points.first() else {
        return String::new();
    };
    let last = points[points.len() - 1];
    let mut out: Vec<String> = Vec::with_capacity(points.len() + 2);
    if points.len() == 1 {
        // A line too short to see: its round ends are the dot.
        return format!("M {} L {}", at(first), at((first.0 + 0.01, first.1)));
    }
    if !smooth || points.len() == 2 {
        out.push(format!("M {}", at(first)));
        out.extend(points[1..].iter().map(|p| format!("L {}", at(*p))));
    } else if closed {
        out.push(format!("M {}", at(mid(last, first))));
        for (i, p) in points.iter().enumerate() {
            let next = points[(i + 1) % points.len()];
            out.push(format!("Q {} {}", at(*p), at(mid(*p, next))));
        }
    } else {
        out.push(format!("M {}", at(first)));
        out.push(format!("L {}", at(mid(first, points[1]))));
        for w in points[1..].windows(2) {
            out.push(format!("Q {} {}", at(w[0]), at(mid(w[0], w[1]))));
        }
        out.push(format!("L {}", at(last)));
    }
    if closed {
        out.push("Z".into());
    }
    out.join(" ")
}

/// Each value's height, from 0 (none) to 1 (the largest): a chart is
/// scaled from 0 to its largest value. Below 0 counts as 0; all 0 is flat.
pub fn heights(values: &[f64]) -> Vec<f64> {
    let top = values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(0.0_f64, f64::max);
    values
        .iter()
        .map(|v| {
            if top > 0.0 && v.is_finite() {
                (v / top).clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .collect()
}

/// A value as a screen reader says it: `120`, `64.5`.
pub fn spoken_number(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    format!("{r}")
}

/// What a screen reader says for a whole chart: "7 bars, lowest 16,
/// highest 600".
pub fn summary(style: &str, values: &[f64]) -> String {
    let n = values.len();
    let what = match (style, n == 1) {
        ("line" | "area", true) => "point",
        ("line" | "area", false) => "points",
        (_, true) => "bar",
        (_, false) => "bars",
    };
    if n == 0 {
        return "no values".into();
    }
    let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    format!(
        "{n} {what}, lowest {}, highest {}",
        spoken_number(lo),
        spoken_number(hi)
    )
}

/// `text` as a QR code: a line per row, top first, `1` for a dark module
/// and `0` for a light one, with the quiet zone round it. Error correction
/// is medium (15% of the code can be lost), the smallest version that fits.
/// None when it's too long for any QR code (about 2,300 bytes).
pub fn modules(text: &str) -> Option<String> {
    let segs = QrSegment::make_segments(text);
    let qr = QrCode::encode_segments_advanced(
        &segs,
        QrCodeEcc::Medium,
        Version::MIN,
        Version::MAX,
        None,
        false,
    )
    .ok()?;
    let size = qr.size();
    let q = QUIET_ZONE as i32;
    let rows: Vec<String> = (-q..size + q)
        .map(|y| {
            (-q..size + q)
                .map(|x| if qr.get_module(x, y) { '1' } else { '0' })
                .collect()
        })
        .collect();
    Some(rows.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_bends_at_its_points() {
        let p = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        assert_eq!(path(&p, false, false), "M 0 0 L 10 0 L 10 10");
        assert_eq!(path(&p, false, true), "M 0 0 L 10 0 L 10 10 Z");
        assert_eq!(path(&p, true, false), "M 0 0 L 5 0 Q 10 0 10 5 L 10 10");
        assert_eq!(
            path(&p, true, true),
            "M 5 5 Q 0 0 5 0 Q 10 0 10 5 Q 10 10 5 5 Z"
        );
        assert_eq!(path(&p[..1], true, false), "M 0 0 L 0.01 0");
        assert_eq!(path(&[], true, false), "");
    }

    /// The modules as a grid, without the quiet zone (checked light).
    fn grid(text: &str) -> Vec<Vec<bool>> {
        let m = modules(text).expect("fits");
        let rows: Vec<Vec<bool>> = m
            .lines()
            .map(|l| l.chars().map(|c| c == '1').collect())
            .collect();
        let n = rows.len();
        assert!(rows.iter().all(|r| r.len() == n), "square");
        for (y, r) in rows.iter().enumerate() {
            for (x, dark) in r.iter().enumerate() {
                let inside = (QUIET_ZONE..n - QUIET_ZONE).contains(&x)
                    && (QUIET_ZONE..n - QUIET_ZONE).contains(&y);
                assert!(inside || !dark, "the quiet zone is light at ({x}, {y})");
            }
        }
        rows[QUIET_ZONE..n - QUIET_ZONE]
            .iter()
            .map(|r| r[QUIET_ZONE..n - QUIET_ZONE].to_vec())
            .collect()
    }

    /// The 7 by 7 finder at (x, y): dark ring, light ring, dark 3 by 3.
    fn finder(g: &[Vec<bool>], x: usize, y: usize) {
        for dy in 0..7 {
            for dx in 0..7 {
                let edge = dx == 0 || dy == 0 || dx == 6 || dy == 6;
                let core = (2..=4).contains(&dx) && (2..=4).contains(&dy);
                assert_eq!(g[y + dy][x + dx], edge || core, "finder at ({x}, {y})");
            }
        }
    }

    /// The format bits round the top-left finder: (error level, mask),
    /// checked against their BCH code.
    fn format(g: &[Vec<bool>]) -> (u32, u32) {
        let at = |x: usize, y: usize| u32::from(g[y][x]);
        let mut bits = 0;
        let mut put = |i: u32, b: u32| bits |= b << i;
        for i in 0..6 {
            put(i, at(8, i as usize));
        }
        put(6, at(8, 7));
        put(7, at(8, 8));
        put(8, at(7, 8));
        for i in 9..15 {
            put(i, at(14 - i as usize, 8));
        }
        let raw = bits ^ 0x5412;
        let data = raw >> 10;
        // BCH(15, 5) with the generator 0x537.
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        assert_eq!((data << 10) | rem, raw, "format bits are a BCH code word");
        (data >> 3, data & 7)
    }

    fn masked(mask: u32, x: usize, y: usize) -> bool {
        match mask {
            0 => (x + y).is_multiple_of(2),
            1 => y.is_multiple_of(2),
            2 => x.is_multiple_of(3),
            3 => (x + y).is_multiple_of(3),
            4 => (x / 3 + y / 2).is_multiple_of(2),
            5 => x * y % 2 + x * y % 3 == 0,
            6 => (x * y % 2 + x * y % 3).is_multiple_of(2),
            _ => ((x + y) % 2 + x * y % 3).is_multiple_of(2),
        }
    }

    /// A version 1 code's 26 code words, read in the standard's zigzag.
    fn codewords(g: &[Vec<bool>], mask: u32) -> Vec<u8> {
        let size = g.len();
        assert_eq!(size, 21, "version 1");
        let function = |x: usize, y: usize| {
            x == 6 || y == 6 || (x <= 8 && y <= 8) || (x >= 13 && y <= 8) || (x <= 8 && y >= 13)
        };
        let mut bits = Vec::new();
        let mut right = size - 1;
        loop {
            if right == 6 {
                right = 5;
            }
            for vert in 0..size {
                for j in 0..2 {
                    let x = right - j;
                    let upward = (right + 1) & 2 == 0;
                    let y = if upward { size - 1 - vert } else { vert };
                    if !function(x, y) {
                        bits.push(g[y][x] ^ masked(mask, x, y));
                    }
                }
            }
            if right < 2 {
                break;
            }
            right -= 2;
        }
        bits.chunks(8)
            .take(26)
            .map(|c| c.iter().fold(0u8, |a, b| (a << 1) | u8::from(*b)))
            .collect()
    }

    fn gf_mul(a: u8, b: u8) -> u8 {
        let mut z: u16 = 0;
        for i in (0..8).rev() {
            z = (z << 1) ^ ((z >> 7) * 0x11D);
            z ^= ((b as u16 >> i) & 1) * a as u16;
        }
        z as u8
    }

    /// Reed-Solomon check words for `data`, as the standard computes them.
    fn ecc(data: &[u8], degree: usize) -> Vec<u8> {
        let mut div = vec![0u8; degree];
        div[degree - 1] = 1;
        let mut root = 1u8;
        for _ in 0..degree {
            for j in 0..degree {
                div[j] = gf_mul(div[j], root);
                if j + 1 < degree {
                    div[j] ^= div[j + 1];
                }
            }
            root = gf_mul(root, 0x02);
        }
        let mut out = vec![0u8; degree];
        for b in data {
            let f = b ^ out.remove(0);
            out.push(0);
            for (o, d) in out.iter_mut().zip(&div) {
                *o ^= gf_mul(*d, f);
            }
        }
        out
    }

    /// Read a version 1-M code back: its mode and text.
    fn decode(text: &str) -> (u32, String) {
        let g = grid(text);
        finder(&g, 0, 0);
        finder(&g, 14, 0);
        finder(&g, 0, 14);
        for (i, row) in g.iter().enumerate().take(13).skip(8) {
            assert_eq!(g[6][i], i.is_multiple_of(2), "timing row");
            assert_eq!(row[6], i.is_multiple_of(2), "timing column");
        }
        assert!(g[13][8], "the dark module");
        let (level, mask) = format(&g);
        assert_eq!(level, 0, "error correction M");
        let words = codewords(&g, mask);
        let (data, check) = words.split_at(16);
        assert_eq!(ecc(data, 10), check, "check words");
        let bit = |i: usize| u32::from((data[i / 8] >> (7 - i % 8)) & 1);
        let read = |at: &mut usize, n: usize| {
            let mut v = 0;
            for _ in 0..n {
                v = (v << 1) | bit(*at);
                *at += 1;
            }
            v
        };
        let mut at = 0;
        let mode = read(&mut at, 4);
        let mut out = String::new();
        match mode {
            // Alphanumeric: pairs in 11 bits.
            2 => {
                const SET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
                let n = read(&mut at, 9) as usize;
                for k in (0..n).step_by(2) {
                    if k + 1 < n {
                        let v = read(&mut at, 11) as usize;
                        out.push(SET[v / 45] as char);
                        out.push(SET[v % 45] as char);
                    } else {
                        out.push(SET[read(&mut at, 6) as usize] as char);
                    }
                }
            }
            // Bytes.
            4 => {
                let n = read(&mut at, 8);
                let bytes: Vec<u8> = (0..n).map(|_| read(&mut at, 8) as u8).collect();
                out = String::from_utf8(bytes).expect("utf-8");
            }
            m => panic!("mode {m}"),
        }
        (mode, out)
    }

    #[test]
    fn a_short_code_reads_back_as_its_text() {
        assert_eq!(decode("HELLO WORLD"), (2, "HELLO WORLD".into()));
        assert_eq!(decode("twila.dev"), (4, "twila.dev".into()));
    }

    #[test]
    fn an_esim_activation_code_is_version_3_with_a_quiet_zone() {
        let text = "LPA:1$smdp.example.com$ABC123";
        let g = grid(text);
        // 29 bytes don't fit version 2-M (26): version 3 is 29 modules.
        assert_eq!(g.len(), 29);
        finder(&g, 0, 0);
        finder(&g, 22, 0);
        finder(&g, 0, 22);
        let (level, _) = format(&g);
        assert_eq!(level, 0);
        assert_eq!(modules(text).unwrap().lines().count(), 29 + 2 * QUIET_ZONE);
        // The same text makes the same code.
        assert_eq!(modules(text), modules(text));
    }

    #[test]
    fn text_too_long_for_a_qr_code_makes_none() {
        assert!(modules(&"x".repeat(3000)).is_none());
        assert!(modules("").is_some());
    }

    #[test]
    fn a_chart_is_scaled_from_zero_to_its_largest_value() {
        assert_eq!(
            heights(&[120.0, 600.0, 0.0, 300.0]),
            vec![0.2, 1.0, 0.0, 0.5]
        );
        // Below zero sits on the axis; all zero is flat.
        assert_eq!(heights(&[-5.0, 10.0]), vec![0.0, 1.0]);
        assert_eq!(heights(&[0.0, 0.0]), vec![0.0, 0.0]);
        assert!(heights(&[]).is_empty());
        assert_eq!(heights(&[f64::NAN, 2.0]), vec![0.0, 1.0]);
    }

    #[test]
    fn a_chart_summary_says_how_many_and_the_range() {
        assert_eq!(
            summary("bar", &[120.0, 64.5, 16.0, 600.0]),
            "4 bars, lowest 16, highest 600"
        );
        assert_eq!(summary("line", &[1.0]), "1 point, lowest 1, highest 1");
        assert_eq!(summary("area", &[]), "no values");
        assert_eq!(spoken_number(2520.5), "2520.5");
        assert_eq!(spoken_number(1.0 / 3.0), "0.33");
    }
}
