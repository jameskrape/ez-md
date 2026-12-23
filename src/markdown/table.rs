//! A pipe table as cells (R-K1g (5), second landing): read from its source
//! lines, changed a cell, row or column at a time, and written back with
//! its columns lined up. Pure functions; the Read view draws and edits.

/// A column's alignment, from the colons of the delimiter row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

/// The cells of a table; `rows[0]` is the header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub align: Vec<Align>,
    pub rows: Vec<Vec<String>>,
}

#[cfg(test)]
thread_local! {
    /// `write_over` calls on this thread, so a test can prove an idle frame writes nothing.
    pub static WRITES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One source line's cells, split on pipes that are not escaped.
fn cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = match t.strip_suffix('|') {
        Some(s) if !s.ends_with('\\') => s,
        _ => t,
    };
    let mut out = vec![String::new()];
    let mut esc = false;
    for c in t.chars() {
        if c == '|' && !esc {
            out.push(String::new());
        } else {
            out.last_mut().unwrap().push(c);
        }
        esc = c == '\\' && !esc;
    }
    out.into_iter().map(|c| c.trim().to_owned()).collect()
}

/// The table in `src` (its lines, header first), or `None` when the second
/// line is not a delimiter row.
pub fn parse(src: &str) -> Option<Table> {
    let lines: Vec<&str> = src.lines().filter(|l| !l.trim().is_empty()).collect();
    let delim = cells(lines.get(1)?);
    let align = delim
        .iter()
        .map(|d| {
            let body = d.trim_matches(':');
            if body.is_empty() || !body.chars().all(|c| c == '-') {
                return None;
            }
            Some(match (d.starts_with(':'), d.ends_with(':')) {
                (true, true) => Align::Center,
                (true, false) => Align::Left,
                (false, true) => Align::Right,
                (false, false) => Align::None,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let n = align.len();
    // GFM: the header has as many cells as the delimiter row.
    if cells(lines[0]).len() != n {
        return None;
    }
    let rows = std::iter::once(lines[0])
        .chain(lines[2..].iter().copied())
        .map(|l| {
            let mut r = cells(l);
            r.resize(n, String::new());
            r
        })
        .collect();
    Some(Table { align, rows })
}

/// The cell holding byte `at` of the table source `src`, as (row, column,
/// byte offset in the cell's text as `parse` gives it); `None` on the
/// delimiter row or a pipe. Rows count as in `Table::rows`, header first.
pub fn locate(src: &str, at: usize) -> Option<(usize, usize, usize)> {
    let mut start = 0;
    let mut n = 0;
    for line in src.split_inclusive('\n') {
        let (rel, blank) = (at.checked_sub(start), line.trim().is_empty());
        start += line.len();
        if blank {
            continue;
        }
        n += 1;
        let rel = rel.filter(|&r| r < line.len());
        let Some(rel) = rel else { continue };
        if n == 2 {
            return None;
        }
        let body = line.trim_end();
        let lead = line.len() - line.trim_start().len();
        let first = lead + usize::from(body[lead..].starts_with('|'));
        let (mut col, mut cell, mut esc) = (0, first, false);
        let mut end = body.len();
        for (i, c) in body.char_indices().skip_while(|(i, _)| *i < first) {
            if c == '|' && !esc {
                if i >= rel {
                    end = i;
                    break;
                }
                col += 1;
                cell = i + 1;
            }
            esc = c == '\\' && !esc;
        }
        if rel < first || rel >= end {
            return None;
        }
        let raw = &body[cell..end];
        let pad = raw.len() - raw.trim_start().len();
        let off = rel.saturating_sub(cell + pad).min(raw.trim().len());
        return Some((if n == 1 { 0 } else { n - 2 }, col, off));
    }
    None
}

/// A cell's text as typed, made safe for one cell: pipes escaped, line
/// breaks folded to spaces.
pub fn cell_text(typed: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in typed.trim().chars() {
        let c = if c == '\n' || c == '\r' { ' ' } else { c };
        if c == '|' && !esc {
            out.push('\\');
        }
        out.push(c);
        esc = c == '\\' && !esc;
    }
    out
}

/// A row or column action, from the table card or the context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    RowAbove,
    RowBelow,
    DeleteRow,
    ColLeft,
    ColRight,
    DeleteCol,
}

impl Action {
    pub const ALL: [(Action, &'static str); 6] = [
        (Action::RowAbove, "Row above"),
        (Action::RowBelow, "Row below"),
        (Action::DeleteRow, "Delete row"),
        (Action::ColLeft, "Column left"),
        (Action::ColRight, "Column right"),
        (Action::DeleteCol, "Delete column"),
    ];
}

impl Table {
    /// Applies `a` at cell (`row`, `col`); returns the cell to go on in.
    pub fn apply(&mut self, a: Action, row: usize, col: usize) -> (usize, usize) {
        match a {
            Action::RowAbove => {
                self.insert_row(row.max(1));
                (row.max(1), col)
            }
            Action::RowBelow => {
                self.insert_row(row + 1);
                (row + 1, col)
            }
            Action::DeleteRow => {
                self.remove_row(row);
                (row.min(self.rows.len() - 1), col)
            }
            Action::ColLeft => {
                self.insert_col(col);
                (row, col)
            }
            Action::ColRight => {
                self.insert_col(col + 1);
                (row, col + 1)
            }
            Action::DeleteCol => {
                self.remove_col(col);
                (row, col.min(self.columns() - 1))
            }
        }
    }

    pub fn columns(&self) -> usize {
        self.align.len()
    }

    /// The source lines for these cells, changing as little of `src` (the
    /// table they were read from) as it can.
    /// A lined-up source re-pads only when a width changed; any other keeps
    /// its unchanged rows as typed and writes changed ones plainly. The
    /// delimiter row keeps its style (`|---|` or `| --- |`).
    pub fn write_over(&self, src: &str) -> String {
        #[cfg(test)]
        WRITES.with(|n| n.set(n.get() + 1));
        let lines: Vec<&str> = src.lines().filter(|l| !l.trim().is_empty()).collect();
        let Some(old) = parse(src) else {
            return self.write();
        };
        // A table nested in a list item keeps its indent on every line.
        let indent = &lines[1][..lines[1].len() - lines[1].trim_start().len()];
        let lines: Vec<&str> = (lines.iter())
            .map(|l| l.strip_prefix(indent).unwrap_or(l))
            .collect();
        let indented = |s: String| {
            (s.lines())
                .map(|l| format!("{indent}{l}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let tight = !lines[1].starts_with("| ");
        if old.write_styled(tight) == lines.join("\n") {
            return indented(self.write_styled(tight));
        }
        let plain = |cells: &[String]| format!("| {} |", cells.join(" | "));
        // Each row keeps its source line when an old row, in order, matches it.
        let (mut out, mut next) = (Vec::new(), 1);
        for (i, row) in self.rows.iter().enumerate() {
            let kept = match i {
                0 => (old.rows[0] == *row).then_some(0),
                _ => (next..old.rows.len()).find(|&k| old.rows[k] == *row),
            };
            out.push(match kept {
                Some(k) => {
                    next = next.max(k + 1);
                    lines[if k == 0 { 0 } else { k + 1 }].to_owned()
                }
                None => plain(row),
            });
            if i == 0 {
                out.push(match old.align == self.align {
                    true => lines[1].to_owned(),
                    false => self.delimiter(&vec![3; self.columns()], tight),
                });
            }
        }
        indented(out.join("\n"))
    }

    /// The source lines, columns padded to line up, no trailing newline.
    pub fn write(&self) -> String {
        self.write_styled(false)
    }

    /// The delimiter row for columns `widths` wide: `|---|` when `tight`,
    /// else `| --- |`.
    fn delimiter(&self, widths: &[usize], tight: bool) -> String {
        let pad = if tight { 2 } else { 0 };
        let cells: Vec<String> = (self.align.iter().zip(widths))
            .map(|(a, w)| {
                let w = w + pad;
                match a {
                    Align::None => "-".repeat(w),
                    Align::Left => format!(":{}", "-".repeat(w - 1)),
                    Align::Right => format!("{}:", "-".repeat(w - 1)),
                    Align::Center => format!(":{}:", "-".repeat(w - 2)),
                }
            })
            .collect();
        match tight {
            true => format!("|{}|", cells.join("|")),
            false => format!("| {} |", cells.join(" | ")),
        }
    }

    /// As `write`, the delimiter row in the `tight` style or not.
    fn write_styled(&self, tight: bool) -> String {
        let width = |c: usize| {
            (self.rows.iter())
                .map(|r| r[c].chars().count())
                .max()
                .unwrap_or(0)
                .max(3)
        };
        let widths: Vec<usize> = (0..self.columns()).map(width).collect();
        let line = |r: &Vec<String>| {
            let cells: Vec<String> = (r.iter().zip(&widths))
                .map(|(c, w)| format!("{c:<w$}"))
                .collect();
            format!("| {} |", cells.join(" | "))
        };
        let mut out = vec![line(&self.rows[0]), self.delimiter(&widths, tight)];
        out.extend(self.rows[1..].iter().map(line));
        out.join("\n")
    }

    /// Sets cell (`row`, `col`) to `typed`, made safe for a cell.
    pub fn set(&mut self, row: usize, col: usize, typed: &str) {
        if let Some(c) = self.rows.get_mut(row).and_then(|r| r.get_mut(col)) {
            *c = cell_text(typed);
        }
    }

    /// An empty body row at index `at` (1 is the first under the header).
    pub fn insert_row(&mut self, at: usize) {
        let at = at.clamp(1, self.rows.len());
        self.rows.insert(at, vec![String::new(); self.columns()]);
    }

    /// Removes body row `row`; the header stays.
    pub fn remove_row(&mut self, row: usize) {
        if row >= 1 && row < self.rows.len() {
            self.rows.remove(row);
        }
    }

    /// An empty column at index `at`.
    pub fn insert_col(&mut self, at: usize) {
        let at = at.min(self.columns());
        self.align.insert(at, Align::None);
        for r in &mut self.rows {
            r.insert(at, String::new());
        }
    }

    /// Removes column `col`; the last column stays.
    pub fn remove_col(&mut self, col: usize) {
        if self.columns() > 1 && col < self.columns() {
            self.align.remove(col);
            for r in &mut self.rows {
                r.remove(col);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A header with more or fewer cells than the delimiter row is no table
    /// to edit by cell: a list marker on the header line would be read as
    /// its first cell.
    #[test]
    fn parse_refuses_a_header_that_does_not_match_the_delimiter() {
        assert_eq!(parse("- | a | b |\n  |---|---|\n  | 1 | 2 |"), None);
        assert_eq!(parse("| a |\n|---|---|"), None);
        assert!(parse("| a | b |\n|---|---|\n| 1 |").is_some());
    }

    /// A table indented under a list item keeps its indent on every line it
    /// rewrites, so the rows stay in the item and the table.
    #[test]
    fn write_over_keeps_an_indented_table_indented() {
        let src = "  | Name | Qty |\n  |------|-----|\n  | ab   | 1   |\n  | cd   | 2   |";
        let mut t = parse(src).unwrap();
        t.set(1, 0, "abc");
        t.insert_row(3);
        let out = t.write_over(src);
        assert_eq!(out.lines().count(), 5, "{out:?}");
        assert!(out.lines().all(|l| l.starts_with("  |")), "{out:?}");
        assert_eq!(parse(&out).unwrap(), t);
        // A lined-up indented table is written lined up, still indented.
        let lined = "  | Name | Qty |\n  | ---- | --- |\n  | ab   | 1   |";
        let mut t = parse(lined).unwrap();
        t.set(1, 0, "abcdef");
        assert_eq!(
            t.write_over(lined),
            "  | Name   | Qty |\n  | ------ | --- |\n  | abcdef | 1   |"
        );
    }

    /// Final review G2: find maps a match in the source to its cell.
    #[test]
    fn locate_finds_the_cell_and_offset() {
        let at = |s: &str| T.find(s).unwrap();
        assert_eq!(locate(T, at("Old")), Some((0, 1, 0)));
        assert_eq!(locate(T, at("38 ms") + 3), Some((1, 1, 3)));
        assert_eq!(locate(T, at("4 ms")), Some((1, 2, 0)));
        // Past an escaped pipe the column holds.
        assert_eq!(locate(T, at("b |")), Some((2, 0, 5)));
        assert_eq!(locate(T, at("x |")), Some((2, 1, 0)));
        assert_eq!(locate(T, at(":--")), None, "delimiter row");
        let cell = &parse(T).unwrap().rows[1][1];
        assert_eq!(&cell[3..5], "ms");
    }

    const T: &str =
        "| Query | Old | New |\n|:--|--:|:-:|\n| word | 38 ms | 4 ms |\n| a \\| b | x |\n";

    #[test]
    fn a_table_reads_as_cells_with_its_alignment() {
        let t = parse(T).unwrap();
        assert_eq!(t.align, [Align::Left, Align::Right, Align::Center]);
        assert_eq!(t.rows[0], ["Query", "Old", "New"]);
        assert_eq!(t.rows[1], ["word", "38 ms", "4 ms"]);
        assert_eq!(
            t.rows[2],
            ["a \\| b", "x", ""],
            "escaped pipe, short row padded"
        );
        assert_eq!(parse("| a |\n| b |\n"), None, "no delimiter row");
    }

    #[test]
    fn a_table_writes_back_lined_up_and_reads_the_same() {
        let t = parse(T).unwrap();
        let out = t.write();
        assert_eq!(
            out,
            "| Query  | Old   | New  |\n\
             | :----- | ----: | :--: |\n\
             | word   | 38 ms | 4 ms |\n\
             | a \\| b | x     |      |"
        );
        assert_eq!(parse(&out).unwrap(), t);
    }

    #[test]
    fn cells_rows_and_columns_change() {
        let mut t = parse(T).unwrap();
        t.set(1, 0, "a|b\nc");
        assert_eq!(t.rows[1][0], "a\\|b c");
        t.insert_row(2);
        assert_eq!(t.rows[2], ["", "", ""]);
        t.remove_row(0);
        assert_eq!(t.rows.len(), 4, "the header stays");
        t.remove_row(2);
        t.insert_col(1);
        assert_eq!(t.rows[0], ["Query", "", "Old", "New"]);
        assert_eq!(t.align[1], Align::None);
        for _ in 0..5 {
            t.remove_col(0);
        }
        assert_eq!(t.columns(), 1, "the last column stays");
        assert_eq!(parse(&t.write()).unwrap(), t);
    }

    /// Editing one cell changes only its row, and the
    /// delimiter row keeps its style; a lined-up table re-pads only when a
    /// column's width changes.
    #[test]
    fn writing_over_the_source_changes_only_what_changed() {
        let lined = "| Query       | Old   |\n|-------------|-------|\n| Single word | 38 ms |\n| Phrase      | 52 ms |";
        let mut t = parse(lined).unwrap();
        t.set(2, 1, "53 ms");
        assert_eq!(
            t.write_over(lined),
            "| Query       | Old   |\n|-------------|-------|\n| Single word | 38 ms |\n| Phrase      | 53 ms |",
            "same widths: one row changes, |---| stays"
        );
        t.set(2, 0, "Phrase again");
        assert_eq!(
            t.write_over(lined),
            "| Query        | Old   |\n|--------------|-------|\n| Single word  | 38 ms |\n| Phrase again | 53 ms |",
            "a wider column re-pads, in the source's delimiter style"
        );
        let ragged = "| a | b |\n|---|:-:|\n| 1 | 2 |\n| 3 | 4 |";
        let mut t = parse(ragged).unwrap();
        t.set(2, 0, "three");
        assert_eq!(
            t.write_over(ragged),
            "| a | b |\n|---|:-:|\n| 1 | 2 |\n| three | 4 |",
            "not lined up: the other rows stay as typed"
        );
        t.insert_row(1);
        assert_eq!(
            t.write_over(ragged),
            "| a | b |\n|---|:-:|\n|  |  |\n| 1 | 2 |\n| three | 4 |"
        );
        assert_eq!(parse(&t.write_over(ragged)).unwrap(), t);
    }

    #[test]
    fn actions_say_where_editing_goes_on() {
        let mut t = parse(T).unwrap();
        assert_eq!(
            t.apply(Action::RowAbove, 0, 1),
            (1, 1),
            "never above the header"
        );
        assert_eq!(t.rows.len(), 4);
        assert_eq!(t.apply(Action::ColRight, 1, 2), (1, 3));
        assert_eq!(t.columns(), 4);
        assert_eq!(t.apply(Action::DeleteRow, 3, 0), (2, 0));
        assert_eq!(t.apply(Action::DeleteCol, 0, 3), (0, 2));
    }
}
