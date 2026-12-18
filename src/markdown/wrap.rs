//! Hard-wrap detection for Live's column (R-J3).

/// The prose lines of `text` (non-blank, outside fenced code, tables and
/// headings) when the document is hard-wrapped: at least 5 of them and at
/// least 95% at most 100 characters. Only the lines of 100 or fewer are
/// returned; `None` for a soft-wrapped document.
pub fn hard_wrapped(text: &str) -> Option<Vec<&str>> {
    let mut fence: Option<&str> = None;
    let mut prose = Vec::new();
    for line in text.lines() {
        let t = line.trim_start();
        if let Some(f) = fence {
            if t.starts_with(f) {
                fence = None;
            }
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = Some(&t[..3]);
            continue;
        }
        let rule = !t.is_empty() && t.trim_end().chars().all(|c| matches!(c, '=' | '-' | ' '));
        if t.is_empty() || t.starts_with('#') || t.starts_with('|') || rule {
            continue;
        }
        prose.push(line);
    }
    let short: Vec<&str> = prose
        .iter()
        .copied()
        .filter(|l| l.chars().count() <= 100)
        .collect();
    (prose.len() >= 5 && short.len() * 100 >= prose.len() * 95).then_some(short)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn welcome_is_hard_wrapped_and_long_lines_are_not() {
        let welcome = include_str!("../../samples/welcome.md");
        let lines = hard_wrapped(welcome).expect("welcome is hard-wrapped");
        assert!(lines.iter().any(|l| l.starts_with("A small, fast")));
        // Headings, fences and tables are not prose.
        assert!(
            lines
                .iter()
                .all(|l| !l.starts_with('#') && !l.starts_with('|'))
        );
        assert!(!lines.iter().any(|l| l.contains("println!")));

        let long = "word ".repeat(40);
        let soft = format!("{long}\n\n{long}\n\n{long}\n\n{long}\n\n{long}\n\nshort\n");
        assert_eq!(hard_wrapped(&soft), None);
        assert_eq!(hard_wrapped("one\ntwo\nthree\nfour\n"), None);
        assert!(hard_wrapped("one\ntwo\nthree\nfour\nfive\n").is_some());
        // 1 long line in 20 is 95% short: still hard-wrapped, and the long
        // line is not a candidate.
        let mut mixed = "short line\n".repeat(19);
        mixed.push_str(&long);
        let got = hard_wrapped(&mixed).expect("95% short is hard-wrapped");
        assert_eq!(got.len(), 19);
    }
}
