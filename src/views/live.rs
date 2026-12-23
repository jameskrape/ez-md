//! Live mode: the shared editor, styled as you type from pulldown-cmark offsets.
//! Markers stay in the text, dimmed, so the file is exactly what was typed.
//! Source uses the same spans flat: one monospace face, markers dimmed.

use super::Env;
use crate::config::groups::Typography;
use crate::doc::Document;
use crate::fonts;
use crate::markdown::spans::{Style, spans};
use crate::theme::Palette;
use eframe::egui::{
    self, Galley, TextBuffer, TextFormat,
    text::{LayoutJob, LayoutSection},
};
use std::ops::Range;
use std::sync::Arc;

pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    env: &mut Env,
) -> egui::text_edit::TextEditOutput {
    let base = env.settings.base_size;
    let font = fonts::body(base);
    // Fenced code is painted as one block behind the text (review 06 S5).
    let behind = ui.painter().add(egui::Shape::Noop);
    let mut layouter = layouter(*env.pal, base, env.settings.typography, Flavor::Live);
    let out = super::source::editor(ui, doc, env, font, Some(&mut layouter));
    let blocks = ui
        .data(|d| d.get_temp::<Cached>(cache_id(Flavor::Live)))
        .map(|c| c.code_blocks)
        .unwrap_or_default();
    let rect = out.response.rect;
    let cr = crate::style::control(ui.visuals());
    let shapes = block_rects(&out.galley, &blocks)
        .into_iter()
        .map(|r| {
            let r = r.translate(out.galley_pos.to_vec2());
            // The fence line's text sits at its row's top: pad above it as
            // Read pads its code card (drive N10).
            let y = r.top() - 6.0..=r.bottom();
            let r = egui::Rect::from_x_y_ranges(rect.left() - super::CODE_HANG..=rect.right(), y);
            egui::Shape::rect_filled(r, cr, env.pal.code_bg.0)
        })
        .collect::<Vec<_>>();
    ui.painter().set(behind, egui::Shape::Vec(shapes));
    out
}

/// One rectangle (galley coordinates, rows' full height) per code block, from
/// the galley's rows in one pass. `blocks` are sorted char ranges.
pub fn block_rects(galley: &Galley, blocks: &[Range<usize>]) -> Vec<egui::Rect> {
    let mut out: Vec<egui::Rect> = Vec::new();
    let mut at = 0;
    let mut next = blocks.iter().peekable();
    for row in &galley.rows {
        let n = row.char_count_including_newline().0;
        while next.peek().is_some_and(|b| b.end <= at) {
            next.next();
        }
        if let Some(b) = next.peek()
            && b.start < at + n.max(1)
            && at < b.end
        {
            let r = row.rect();
            match out.last_mut() {
                // Contiguous rows extend the block; a gap starts a new one.
                Some(last) if (last.bottom() - r.top()).abs() < 1.0 => last.max.y = r.bottom(),
                _ => out.push(r),
            }
        }
        at += n;
    }
    out
}

/// How one span is drawn in Live.
pub fn format(s: Style, pal: &Palette, base: f32, t: &Typography) -> TextFormat {
    let syn = &pal.syntax;
    let size = base * t.heading(s.heading);
    let mono = s.code || s.code_block || s.table;
    // R-Q4a: with italics off, emphasis is bold and quotes are upright.
    let bold = s.heading > 0 || s.strong || (s.emphasis && !t.italics);
    let italic = (s.emphasis || s.quote) && t.italics;
    // A table keeps body size so its columns line up as written (R-A9).
    let code_size = if s.table { 1.0 } else { t.code_size };
    let font_id = match (mono, bold, italic) {
        (true, true, _) => fonts::mono_bold(size * code_size),
        (true, false, _) => fonts::mono(size * code_size),
        (false, true, true) => egui::FontId::new(size, fonts::family(fonts::BODY_BOLD_ITALIC)),
        (false, true, false) => fonts::body_bold(size),
        (false, false, true) => fonts::body_italic(size),
        (false, false, false) => fonts::body(size),
    };
    // Text color: the most specific role wins.
    let text = if s.heading == 6 {
        pal.muted
    } else if s.heading > 0 {
        syn.heading
    } else if s.code || s.code_block {
        syn.code
    } else if s.link {
        syn.link
    } else if s.strong {
        syn.strong
    } else if s.emphasis {
        syn.emphasis
    } else if s.quote {
        syn.quote
    } else {
        pal.ink
    };
    // Markers: heading markers take the accent (Dracula's is purple, R-F32) and
    // links their color; the rest take their role color where the theme gives
    // one (Dracula) and the dimmed marker color otherwise (Light, Dark).
    let role = |c: crate::theme::Hex| if c == pal.ink { syn.marker } else { c };
    let marker = if s.heading > 0 {
        pal.accent
    } else if s.link {
        syn.link
    } else if s.code || s.code_block {
        role(syn.code)
    } else if s.strong {
        role(syn.strong)
    } else if s.emphasis {
        role(syn.emphasis)
    } else if s.list {
        role(syn.list)
    } else if s.quote {
        role(syn.quote)
    } else {
        syn.marker
    };
    let color = if s.marker { marker.0 } else { text.0 };
    // Inline code keeps its line's height; only fenced code is set tighter.
    let line_height = if s.heading > 0 {
        size * t.heading_line_height
    } else if s.code_block {
        font_id.size * t.code_line_height
    } else {
        size * t.body_line_height
    };
    TextFormat {
        line_height: Some(line_height),
        font_id,
        color,
        background: if s.code && !s.code_block {
            pal.code_bg.0
        } else {
            egui::Color32::TRANSPARENT
        },
        strikethrough: egui::Stroke::new(if s.strike && !s.marker { 1.0 } else { 0.0 }, color),
        ..Default::default()
    }
}

/// How one span is drawn in Source: one face and size, markers dimmed.
pub fn format_source(s: Style, pal: &Palette, base: f32, t: &Typography) -> TextFormat {
    let color = if s.marker { pal.syntax.marker } else { pal.ink };
    TextFormat::simple(fonts::mono(base * t.code_size), color.0)
}

/// Which editor a job is for: Live styles in place; Source keeps one
/// monospace face and only dims the markers (brief requirement 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flavor {
    Live,
    Source,
}

/// A layout job and the char ranges of its fenced code blocks.
pub struct Built {
    pub job: LayoutJob,
    pub code_blocks: Vec<Range<usize>>,
}

/// The layout job for `text`. `measure` gives a run's width in a font (for
/// the hanging indent of list and quote lines).
pub fn job(
    text: &str,
    pal: &Palette,
    base: f32,
    t: &Typography,
    flavor: Flavor,
    measure: &mut dyn FnMut(&str, &egui::FontId) -> f32,
) -> Built {
    let live = flavor == Flavor::Live;
    let bytes = text.as_bytes();
    // Spans cut at every line start, so each line can carry its own indent.
    let mut pieces: Vec<(Range<usize>, Style)> = Vec::new();
    for (r, s) in spans(text) {
        let mut a = r.start;
        for (i, _) in text[r.clone()].match_indices('\n') {
            let cut = r.start + i + 1;
            if cut < r.end {
                pieces.push((a..cut, s));
                a = cut;
            }
        }
        pieces.push((a..r.end, s));
    }
    // A file has a few dozen distinct styles: build each format once, and merge
    // neighbors that draw the same (fewer sections is less layout work).
    let mut formats: std::collections::HashMap<Style, TextFormat> = Default::default();
    let mut fmt = |s: Style| {
        formats
            .entry(s)
            .or_insert_with(|| match flavor {
                Flavor::Live => format(s, pal, base, t),
                Flavor::Source => format_source(s, pal, base, t),
            })
            .clone()
    };
    let mut job = LayoutJob {
        text: text.to_owned(),
        ..Default::default()
    };
    let mut code_blocks: Vec<Range<usize>> = Vec::new();
    let mut chars = 0;
    // Each hanging line's marker run, line start to text start, in bytes.
    let mut hangs: Vec<(usize, usize)> = Vec::new();
    for (k, (r, s)) in pieces.iter().enumerate() {
        let (r, s) = (r.clone(), *s);
        let mut f = fmt(s);
        let starts_line = r.start == 0 || bytes[r.start - 1] == b'\n';
        let mut indent = 0.0;
        let mut hang_end = r.start;
        if live && starts_line {
            // A blank line is a gap, not a line, except above a heading
            // (design review S4).
            if bytes[r.start] == b'\n' && !s.code_block && bytes.get(r.start + 1) != Some(&b'#') {
                f.line_height = Some(base * 0.9);
            }
            // Wrapped list and quote lines hang under their text (review 06 S6).
            if s.marker && (s.list || s.quote) {
                for (r2, s2) in &pieces[k..] {
                    if !s2.marker || (r2.start > r.start && bytes[r2.start - 1] == b'\n') {
                        break;
                    }
                    let run = text[r2.clone()].trim_end_matches('\n');
                    indent += measure(run, &fmt(*s2).font_id);
                    hang_end = r2.end;
                }
                hangs.push((r.start, hang_end));
            }
        }
        let n = text[r.clone()].chars().count();
        if live && s.code_block {
            match code_blocks.last_mut() {
                Some(b) if b.end == chars => b.end += n,
                _ => code_blocks.push(chars..chars + n),
            }
        }
        chars += n;
        match job.sections.last_mut() {
            // A section that crosses a line start gives that line its indent.
            Some(last)
                if last.format == f
                    && indent == 0.0
                    && !(starts_line && last.wrap_indent != 0.0) =>
            {
                last.byte_range.end = r.end.into()
            }
            _ => job.sections.push(LayoutSection {
                leading_space: 0.0,
                wrap_indent: indent,
                byte_range: r.start.into()..r.end.into(),
                format: f,
            }),
        }
    }
    if live {
        super::space_out(&mut job, t, base);
        hang_spacing(&mut job, &hangs);
    }
    Built { job, code_blocks }
}

/// Text spacing adds room before every glyph but a line's first: a hang
/// takes the marker's share and the text's first glyph's (round 11 L1).
fn hang_spacing(job: &mut LayoutJob, hangs: &[(usize, usize)]) {
    let at = |s: &[LayoutSection], b: usize| s.partition_point(|x| x.byte_range.end.0 <= b);
    for &(start, end) in hangs {
        let line = &job.text[start..];
        let extra: f32 = (line.char_indices().skip(1))
            .map(|(i, c)| (start + i, c))
            .take_while(|&(b, c)| b <= end && c != '\n')
            .map(|(b, _)| {
                job.sections[at(&job.sections, b)]
                    .format
                    .extra_letter_spacing
            })
            .sum();
        let first = at(&job.sections, start);
        job.sections[first].wrap_indent += extra;
    }
}

/// The last galley and what it was built from.
#[derive(Clone)]
struct Cached {
    hash: u64,
    pal: Palette,
    base: f32,
    t: Typography,
    fonts: u64,
    galley: Arc<Galley>,
    code_blocks: Arc<Vec<Range<usize>>>,
}

fn cache_id(flavor: Flavor) -> egui::Id {
    egui::Id::unique(("editor-galley", flavor))
}

#[cfg(test)]
/// The galley the layouter made last for `flavor`, if any.
pub fn last_galley(ctx: &egui::Context, flavor: Flavor) -> Option<Arc<Galley>> {
    ctx.data(|d| d.get_temp::<Cached>(cache_id(flavor)))
        .map(|c| c.galley)
}

/// The editor's layouter. The parse is cached in egui memory on (text hash,
/// theme, size, type scale, installed fonts), so idle frames and repeat calls in one frame never re-parse.
/// The job still goes through egui every frame: egui keeps its per-paragraph
/// galleys only while they are used each pass, and those make a keystroke
/// re-lay out just the edited paragraph. Wrap width and fonts are egui's to key.
pub fn layouter(
    pal: Palette,
    base: f32,
    t: Typography,
    flavor: Flavor,
) -> impl FnMut(&egui::Ui, &dyn TextBuffer, f32) -> Arc<Galley> {
    move |ui, buf, wrap| {
        let text = buf.as_str();
        let hash = egui::util::hash(text);
        let key = cache_id(flavor);
        // Marker widths and code seating are measured in the fonts drawing
        // this pass: a settings reload installs new ones a frame later (L1).
        let fonts = crate::fonts::installed(ui.ctx());
        let (job, code_blocks) = match ui.data(|d| d.get_temp::<Cached>(key)) {
            Some(c)
                if c.hash == hash
                    && c.pal == pal
                    && c.base == base
                    && c.t == t
                    && c.fonts == fonts =>
            {
                ((*c.galley.job).clone(), c.code_blocks)
            }
            _ => {
                let b = ui.fonts_mut(|f| {
                    let mut b = job(text, &pal, base, &t, flavor, &mut |s, font| {
                        s.chars().map(|c| f.glyph_width(font, c)).sum()
                    });
                    super::seat_code(&mut b.job, f);
                    b
                });
                (b.job, Arc::new(b.code_blocks))
            }
        };
        let mut job = job;
        job.wrap.max_width = wrap;
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let c = Cached {
            hash,
            pal,
            base,
            t,
            fonts,
            galley: galley.clone(),
            code_blocks,
        };
        ui.data_mut(|d| d.insert_temp(key, c));
        galley
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DRACULA, LIGHT};

    fn ty() -> Typography {
        Typography::default()
    }

    fn st(f: impl FnOnce(&mut Style)) -> Style {
        let mut s = Style::default();
        f(&mut s);
        s
    }

    #[test]
    fn headings_code_links_and_markers_format() {
        let h1 = format(st(|s| s.heading = 1), &LIGHT, 16.0, &ty());
        assert_eq!(h1.font_id, fonts::body_bold(32.0));
        assert_eq!(h1.color, LIGHT.syntax.heading.0);
        let h6 = format(st(|s| s.heading = 6), &LIGHT, 16.0, &ty());
        assert_eq!(h6.font_id.size, 16.0 * 0.9);
        assert_eq!(h6.color, LIGHT.muted.0);
        let hm = format(
            st(|s| (s.heading, s.marker) = (2, true)),
            &LIGHT,
            16.0,
            &ty(),
        );
        assert_eq!(hm.color, LIGHT.accent.0);
        assert_eq!(
            format(
                st(|s| (s.heading, s.marker) = (2, true)),
                &DRACULA,
                16.0,
                &ty()
            )
            .color,
            DRACULA.syntax.heading.0
        );
        let code = format(st(|s| s.code = true), &LIGHT, 16.0, &ty());
        assert_eq!(code.font_id.family, fonts::family(fonts::MONO));
        assert_eq!(code.background, LIGHT.code_bg.0);
        let link = format(st(|s| s.link = true), &DRACULA, 16.0, &ty());
        assert_eq!(link.color, DRACULA.syntax.link.0);
        let bold_marker = st(|s| (s.strong, s.marker) = (true, true));
        assert_eq!(
            format(bold_marker, &LIGHT, 16.0, &ty()).color,
            LIGHT.syntax.marker.0
        );
        assert_eq!(
            format(bold_marker, &DRACULA, 16.0, &ty()).color,
            DRACULA.syntax.strong.0
        );
        let strike = format(st(|s| s.strike = true), &LIGHT, 16.0, &ty());
        assert!(strike.strikethrough.width > 0.0);
        let em = format(st(|s| s.emphasis = true), &LIGHT, 16.0, &ty());
        assert_eq!(em.font_id, fonts::body_italic(16.0));
    }

    /// R-Q4a: with italics off, emphasis is upright bold in the emphasis colour
    /// and quotes are upright (Rello and Baeza-Yates 2013; BDA guidance).
    #[test]
    fn italics_off_draws_emphasis_bold_and_quotes_upright() {
        let t = Typography {
            italics: false,
            ..ty()
        };
        let em = format(st(|s| s.emphasis = true), &DRACULA, 16.0, &t);
        assert_eq!(em.font_id, fonts::body_bold(16.0));
        assert_eq!(em.color, DRACULA.syntax.emphasis.0);
        let both = format(
            st(|s| (s.emphasis, s.strong) = (true, true)),
            &LIGHT,
            16.0,
            &t,
        );
        assert_eq!(both.font_id, fonts::body_bold(16.0));
        let quote = format(st(|s| s.quote = true), &DRACULA, 16.0, &t);
        assert_eq!(quote.font_id, fonts::body(16.0));
    }

    #[test]
    fn job_covers_the_text() {
        let t = "# Hé\n**b** `c`\n";
        let j = built(t, Flavor::Live).job;
        assert_eq!(j.text, t);
        assert_eq!(j.sections.last().unwrap().byte_range.end.0, t.len());
    }

    /// Every char measures 10 points wide, so indents are easy to read.
    fn built(t: &str, flavor: Flavor) -> Built {
        job(t, &LIGHT, 16.0, &ty(), flavor, &mut |s, _| {
            s.chars().count() as f32 * 10.0
        })
    }

    /// The section that holds byte `at`.
    fn sec(j: &LayoutJob, at: usize) -> &LayoutSection {
        j.sections
            .iter()
            .find(|s| s.byte_range.start.0 <= at && at < s.byte_range.end.0)
            .unwrap()
    }

    #[test]
    fn links_code_and_line_heights_read_cleanly() {
        // No underline: epaint draws it at the font box bottom, under the next
        // row (review 06 S4); color and brackets already say link.
        let link = format(st(|s| s.link = true), &LIGHT, 16.0, &ty());
        assert_eq!(link.underline.width, 0.0);
        // Fenced code is one painted block, not a per-glyph surface (S5).
        let fence = format(st(|s| s.code_block = true), &LIGHT, 16.0, &ty());
        assert_eq!(fence.background, egui::Color32::TRANSPARENT);
        // Inline code keeps its surface and its line's height (N4).
        let code = format(st(|s| s.code = true), &LIGHT, 16.0, &ty());
        assert_eq!(code.background, LIGHT.code_bg.0);
        assert_eq!(code.line_height, Some(16.0 * 1.55));
        let h2code = format(st(|s| (s.code, s.heading) = (true, 2)), &LIGHT, 16.0, &ty());
        assert_eq!(h2code.line_height, Some(16.0 * 1.6 * 1.2));
    }

    #[test]
    fn blank_lines_are_short_except_above_a_heading() {
        let t = "Para\n\n## Head\n\nText\n\n```\nx\n\ny\n```\n";
        let j = built(t, Flavor::Live).job;
        let lh = |at: usize| sec(&j, at).format.line_height;
        // The blank line above a heading stays a full line; the one under it
        // is a gap, so the heading binds to its text (design review S4).
        assert_eq!(lh(t.find("\n\n## ").unwrap() + 1), Some(16.0 * 1.55));
        assert_eq!(lh(t.find("\n\nText").unwrap() + 1), Some(16.0 * 0.9));
        // Inside a fence a blank line is a code line.
        assert_eq!(lh(t.find("x\n\ny").unwrap() + 2), Some(16.0 * 0.9 * 1.45));
    }

    #[test]
    fn wrapped_list_and_quote_lines_hang_under_their_text() {
        let t = "- item\n  - nested\n> quote\nplain\n";
        let j = built(t, Flavor::Live).job;
        let indent = |at: usize| sec(&j, at).wrap_indent;
        assert_eq!(indent(0), 20.0);
        assert_eq!(sec(&j, 0).byte_range.start.0, 0);
        let nested = t.find("  - ").unwrap();
        assert_eq!(sec(&j, nested).byte_range.start.0, nested);
        assert_eq!(indent(nested), 40.0);
        let quote = t.find("> ").unwrap();
        assert_eq!(indent(quote), 20.0);
        let plain = t.find("plain").unwrap();
        assert_eq!(sec(&j, plain).byte_range.start.0, plain);
        assert_eq!(indent(plain), 0.0);
    }

    #[test]
    fn code_blocks_are_reported_in_chars() {
        let t = "é\n```\nx\n```\nafter\n";
        let b = built(t, Flavor::Live);
        let start = t[..t.find("```").unwrap()].chars().count();
        let end = t[..t.rfind("```").unwrap() + 3].chars().count();
        assert_eq!(b.code_blocks, vec![start..end]);
    }

    #[test]
    fn source_dims_markers_in_one_face() {
        let t = "# Head **b** `c` [l](u)\n> q\n";
        let j = built(t, Flavor::Source).job;
        let mono = fonts::mono(16.0 * 0.9);
        assert!(j.sections.iter().all(|s| s.format.font_id == mono));
        assert!(j.sections.iter().all(|s| s.format.line_height.is_none()));
        assert_eq!(sec(&j, 0).format.color, LIGHT.syntax.marker.0);
        assert_eq!(sec(&j, t.find("Head").unwrap()).format.color, LIGHT.ink.0);
        assert_eq!(
            sec(&j, t.find("**").unwrap()).format.color,
            LIGHT.syntax.marker.0
        );
        assert_eq!(
            sec(&j, t.find("> ").unwrap()).format.color,
            LIGHT.syntax.marker.0
        );
        assert!(built(t, Flavor::Source).code_blocks.is_empty());
    }
}
