//! "Did you mean ...?" for misspelled names.

/// The closest candidate to `typo`, if it's close enough to be a likely typo.
/// A different-case match wins (`button` → `Button`), then the smallest edit
/// distance, counting a swap of two neighbours as one edit.
pub fn closest<'a>(typo: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let lower = typo.to_lowercase();
    let limit = match typo.chars().count() {
        0..=2 => 0,
        3..=5 => 1,
        6..=9 => 2,
        _ => 3,
    };
    let mut best: Option<(usize, &str)> = None;
    for c in candidates {
        if c == typo {
            continue;
        }
        let d = if c.to_lowercase() == lower {
            0
        } else {
            distance(typo, c)
        };
        if d <= limit && best.is_none_or(|(b, name)| (d, c) < (b, name)) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c)
}

/// Optimal string alignment distance.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::closest;

    #[test]
    fn finds_likely_typos() {
        let views = ["Button", "Text", "TextField", "Toggle"];
        assert_eq!(closest("Buton", views), Some("Button"));
        assert_eq!(closest("button", views), Some("Button"));
        assert_eq!(closest("Txet", views), Some("Text"));
        assert_eq!(closest("TextFeild", views), Some("TextField"));
        assert_eq!(closest("Slider", views), None);
        assert_eq!(closest("x", ["y"]), None);
    }
}
