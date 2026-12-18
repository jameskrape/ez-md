//! Read mode: the document fully rendered, read-only. The text is parsed into a
//! block model once per change (`model`), block heights are measured once per
//! layout, and blocks outside the viewport are skipped by their cached height.

pub mod edit;
pub mod images;
pub mod model;

use super::Env;
use crate::doc::Document;
use crate::fonts;
use crate::settings::{TableFigures, TableNumberAlign, Typography};
use crate::theme::Palette;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::text_selection::LabelSelectionState;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Frame, Galley, Id, Margin, OpenUrl, Pos2, Rect,
    ScrollArea, Sense, Stroke, UiBuilder, pos2, vec2,
};
use model::{Align, Block, Cell, Inline, Item};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

fn hash_of(v: impl Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// One tab's parsed document, the measured height of each top-level block and
/// its images. It lives in the `Document`, so it goes when the tab closes.
#[derive(Default)]
pub struct Cache {
    text_hash: Option<u64>,
    layout_key: u64,
    pub blocks: Arc<Vec<Block>>,
    heights: Vec<Option<f32>>,
    /// Heights of a top-level list's items by (block, item), so a long list
    /// is culled item by item (review 03 S9).
    items: std::collections::HashMap<(usize, usize), f32>,
    images: images::Images,
    /// Editable Read: drawn tables' and images' heights by (source, width).
    drawn: std::collections::HashMap<u64, f32>,
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "read::Cache({} blocks)", self.blocks.len())
    }
}

impl Cache {
    /// Re-parses only when the text changed, and forgets block heights when the
    /// text or the layout (`layout_key`: width, sizes, fonts, theme, scale,
    /// folder) changed. Returns whether it parsed.
    pub fn sync(&mut self, text: &str, layout_key: u64) -> bool {
        let h = hash_of(text);
        let parse = self.text_hash != Some(h);
        if parse {
            self.text_hash = Some(h);
            self.blocks = Arc::new(model::parse(text));
        }
        if parse || layout_key != self.layout_key {
            self.layout_key = layout_key;
            self.heights = vec![None; self.blocks.len()];
            self.items.clear();
        }
        parse
    }
}

/// What every block needs to draw itself.
struct R<'a> {
    pal: &'a Palette,
    b: f32,
    /// Scale, line heights and spacing (`typography`).
    t: Typography,
    dracula: bool,
    dir: Option<&'a Path>,
    doc_id: u64,
    images: &'a mut images::Images,
    copied: &'a mut Option<String>,
    /// List nesting: bullets alternate disc, ring, square.
    depth: usize,
    /// List and quote nesting, for `NEST_MAX`.
    nest: usize,
    /// Code blocks drawn so far this frame, to give each its own id (S8).
    code_n: usize,
    /// Tables drawn so far this frame, for their scroll ids.
    table_n: usize,
    /// Drawn over the editor (R-K1a): paint only, so clicks reach the text.
    inert: bool,
    /// The last table's cells as (row, column, area), header row 0, and
    /// whether it was wider than the column; editable Read edits them in
    /// place (R-K1g (5)).
    cells: Vec<(usize, usize, Rect)>,
    table_wide: bool,
    /// The last table's columns of numbers, those drawn in the interface
    /// face (R-Q11) and each column's alignment (R-Q16); while one of its
    /// cells is edited, the number classes frozen for it.
    numeric: Vec<bool>,
    lining: Vec<bool>,
    aligns: Vec<Align>,
    frozen: Option<Vec<bool>>,
    /// A thematic break follows the block being drawn: a table leaves off its
    /// closing rule (review 08 P3).
    rule_after: bool,
    /// Item heights for culling a top-level list (`None` in editable Read),
    /// and the block index of the list about to be drawn at the top level.
    items: Option<&'a mut std::collections::HashMap<(usize, usize), f32>>,
    top_list: Option<usize>,
}

/// The base style of a run of text before inline styles apply.
#[derive(Clone, Copy)]
struct Base {
    size: f32,
    bold: bool,
    italic: bool,
    color: Color32,
    lh: f32,
    /// Plain text in the interface face, for its lining figures (R-Q11).
    lining: bool,
}

/// Read edits in place (R-K1a) unless the file is lossy or past the Live cap;
/// then it is this block renderer, read-only.
pub fn editable(doc: &Document) -> bool {
    !doc.read_only && doc.text.len() <= super::read_max()
}

pub fn show(ui: &mut egui::Ui, doc: &mut Document, env: &mut Env) {
    let b = env.settings.base_size;
    let width = ui.available_width();
    let ctx = ui.ctx().clone();
    let dir = doc.path.as_deref().and_then(Path::parent);
    let key = layout_key(width, env.settings, env.pal, ctx.pixels_per_point(), dir);
    let cache = &mut doc.read;
    cache.sync(&doc.text, key);
    cache.images.begin_frame();
    let mut copied = None;
    let mut r = R {
        pal: env.pal,
        b,
        t: env.settings.typography,
        dracula: env.pal.quote_italic,
        dir,
        doc_id: doc.id,
        images: &mut cache.images,
        copied: &mut copied,
        depth: 0,
        nest: 0,
        code_n: 0,
        table_n: 0,
        inert: false,
        cells: Vec::new(),
        table_wide: false,
        numeric: Vec::new(),
        lining: Vec::new(),
        aligns: Vec::new(),
        frozen: None,
        rule_after: false,
        items: Some(&mut cache.items),
        top_list: None,
    };

    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    // Room above the first line, so an opening H1 is not pressed to the edge.
    ui.add_space(b * r.t.top_space);
    let blocks = cache.blocks.clone();
    // Find (R-F28): the block holding the match is tinted, and scrolled to on a jump.
    let found = env
        .find_highlight
        .as_ref()
        .and_then(|h| crate::find::block_index(&doc.text, h.start, blocks.len()));
    let mut prev = None;
    for (i, blk) in blocks.iter().enumerate() {
        ui.add_space(gap(prev, blk, b, 1.0, &r.t));
        prev = Some(blk);
        let top = ui.cursor().top();
        let hit = found == Some(i);
        if let Some(h) = cache.heights[i] {
            let rect = Rect::from_min_size(ui.cursor().min, vec2(width, h));
            if !ui.is_rect_visible(rect) && !(hit && env.find_scroll) {
                ui.add_space(h);
                // Keep code ids stable whether or not earlier blocks were drawn.
                r.code_n += count(blk, &|b| matches!(b, Block::Code { .. }));
                r.table_n += count(blk, &|b| matches!(b, Block::Table { .. }));
                continue;
            }
        }
        let tint = ui.painter().add(egui::Shape::Noop);
        // A find jump draws the whole list, so its match can be scrolled to.
        let list = matches!(blk, Block::List { .. });
        r.top_list = (list && !(hit && env.find_scroll)).then_some(i);
        r.rule_after = matches!(blocks.get(i + 1), Some(Block::Rule));
        block(ui, &mut r, blk, false);
        r.top_list = None;
        cache.heights[i] = Some(ui.cursor().top() - top);
        if hit {
            let rect = Rect::from_min_max(
                pos2(ui.min_rect().left(), top),
                pos2(ui.min_rect().left() + width, ui.cursor().top()),
            );
            let fill = crate::find::block_tint(env.pal);
            ui.painter().set(
                tint,
                egui::Shape::rect_filled(
                    rect.expand2(vec2(8.0, 4.0)),
                    crate::style::control(ui.visuals()),
                    fill,
                ),
            );
            if env.find_scroll {
                crate::find::reveal(ui, rect);
            }
        }
    }

    if let Some(code) = copied {
        ctx.copy_text(code);
        env.toast.show(&ctx, "Copied");
    }
}

/// Everything that changes a block's layout (review 03 S4). The palette, not the
/// theme name: "System" changes colour without a new name (R-Q2).
fn layout_key(
    width: f32,
    s: &crate::settings::Settings,
    pal: &crate::theme::Palette,
    ppp: f32,
    dir: Option<&Path>,
) -> u64 {
    hash_of((
        width.to_bits(),
        s.base_size.to_bits(),
        &s.body_font,
        &s.mono_font,
        format!("{pal:?}"),
        format!("{:?}", s.typography),
        ppp.to_bits(),
        dir,
    ))
}

/// Blocks matching `f` within `blk`, itself included.
fn count(blk: &Block, f: &dyn Fn(&Block) -> bool) -> usize {
    let inner = match blk {
        Block::Quote(inner) => inner.iter().map(|b| count(b, f)).sum(),
        Block::List { items, .. } => items
            .iter()
            .flat_map(|i| &i.blocks)
            .map(|b| count(b, f))
            .sum(),
        _ => 0,
    };
    inner + usize::from(f(blk))
}

/// Space above `cur`: headings get more room above than below, and nested
/// content (`scale` below 1) sits tighter.
fn gap(prev: Option<&Block>, cur: &Block, b: f32, scale: f32, t: &Typography) -> f32 {
    let Some(prev) = prev else { return 0.0 };
    let base = match (prev, cur) {
        (_, Block::Heading(1 | 2, _)) => t.space_above_h1_h2,
        (_, Block::Heading(..)) => t.space_above_heading,
        (Block::Heading(..), _) => t.space_below_heading,
        _ => t.paragraph_spacing,
    };
    b * base * scale
}

fn block(ui: &mut egui::Ui, r: &mut R, blk: &Block, quoted: bool) {
    let b = r.b;
    let body = Base {
        size: b,
        bold: false,
        italic: quoted && r.dracula && r.t.italics,
        color: if quoted {
            r.pal.syntax.quote.0
        } else {
            r.pal.ink.0
        },
        lh: r.t.body_line_height,
        lining: false,
    };
    match blk {
        Block::Paragraph(inl) => rich(ui, r, inl, body),
        Block::Heading(level, inl) => {
            let size = b * r.t.heading(*level);
            let color = if *level == 6 {
                r.pal.muted.0
            } else {
                r.pal.syntax.heading.0
            };
            let base = Base {
                size,
                bold: true,
                italic: false,
                color,
                lh: r.t.heading_line_height,
                lining: false,
            };
            rich(ui, r, inl, base);
        }
        Block::List { start, items } => list(ui, r, *start, items, quoted),
        Block::Quote(inner) => quote(ui, r, inner),
        Block::Code { code, .. } => code_block(ui, r, code),
        Block::Table { aligns, head, rows } => table(ui, r, aligns, head, rows),
        Block::Rule => {
            let w = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(vec2(w, b * 1.2), Sense::hover());
            let c = r.pal.mark().gamma_multiply(0.45);
            ui.painter()
                .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, c));
        }
    }
}

/// Nested blocks (list items, quotes) with tighter spacing.
fn blocks(ui: &mut egui::Ui, r: &mut R, list: &[Block], quoted: bool, scale: f32) {
    let mut prev = None;
    for blk in list {
        ui.add_space(gap(prev, blk, r.b, scale, &r.t));
        prev = Some(blk);
        block(ui, r, blk, quoted);
    }
}

/// Width of a list's marker gutter: 1.7B, or wider so the widest number
/// (`widest` points) keeps 0.15B to its left (review 03 S15).
pub(super) fn list_gutter(b: f32, widest: f32) -> f32 {
    (b * 1.7).max(widest + b * 0.6)
}

fn list(ui: &mut egui::Ui, r: &mut R, start: Option<u64>, items: &[Item], quoted: bool) {
    let b = r.b;
    let widest = start.map_or(0.0, |n| {
        let last = format!("{}.", n + items.len().saturating_sub(1) as u64);
        ui.ctx().fonts_mut(|f| {
            f.layout_no_wrap(last, fonts::body(b), Color32::WHITE)
                .size()
                .x
        })
    });
    let gutter = list_gutter(b, widest);
    // Past NEST_MAX levels the text stops moving right; the marker hangs
    // into the gutter of the level above (a11y-edge AE-8).
    let room = if r.nest >= NEST_MAX { 0.0 } else { gutter };
    let w = ui.available_width();
    // Nesting depth from the indent: bullets alternate disc, ring, square.
    let depth = r.depth;
    r.depth += 1;
    r.nest += 1;
    let cull = r.top_list.take();
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            ui.add_space(b * r.t.list_item_spacing);
        }
        let top = ui.cursor().min;
        let known = cull.and_then(|bi| r.items.as_ref()?.get(&(bi, i)).copied());
        if let Some(h) = known
            && !ui.is_rect_visible(Rect::from_min_size(top, vec2(w, h)))
        {
            ui.add_space(h);
            // Keep code and table ids stable, as the block loop does.
            for blk in &it.blocks {
                r.code_n += count(blk, &|b| matches!(b, Block::Code { .. }));
                r.table_n += count(blk, &|b| matches!(b, Block::Table { .. }));
            }
            continue;
        }
        ui.horizontal_top(|ui| {
            ui.add_space(room);
            ui.vertical(|ui| {
                ui.set_width((w - room).max(b * 4.0));
                blocks(ui, r, &it.blocks, quoted, 0.45);
            });
        });
        if let (Some(bi), Some(m)) = (cull, r.items.as_mut()) {
            m.insert((bi, i), ui.cursor().min.y - top.y);
        }
        // The marker sits on the first line's center, in the gutter.
        let cy = top.y + b * r.t.body_line_height / 2.0;
        let gx = top.x + room - gutter;
        let marker = if quoted {
            r.pal.syntax.quote.0
        } else {
            r.pal.syntax.list.0
        };
        let p = ui.painter();
        match (it.task, start) {
            (Some(done), _) => {
                let s = b * 0.78;
                let rect = Rect::from_center_size(pos2(gx + gutter * 0.45, cy), vec2(s, s));
                if done {
                    p.rect_filled(rect, crate::style::TASK_BOX, r.pal.accent.0);
                    let pts = [
                        rect.lerp_inside(vec2(0.22, 0.52)),
                        rect.lerp_inside(vec2(0.42, 0.72)),
                        rect.lerp_inside(vec2(0.78, 0.3)),
                    ];
                    p.line(pts.to_vec(), Stroke::new(b * 0.11, r.pal.page.0));
                } else {
                    p.rect_stroke(
                        rect,
                        crate::style::TASK_BOX,
                        Stroke::new(1.3, r.pal.mark()),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            (None, Some(n)) => {
                p.text(
                    pos2(gx + gutter - b * 0.45, cy),
                    Align2::RIGHT_CENTER,
                    format!("{}.", n + i as u64),
                    fonts::body(b),
                    marker,
                );
            }
            (None, None) => {
                let c = pos2(gx + gutter * 0.45, cy);
                let rad = b * 0.15;
                match depth % 3 {
                    0 => p.circle_filled(c, rad, marker),
                    1 => p.circle_stroke(c, rad, Stroke::new(1.2, marker)),
                    _ => {
                        p.rect_filled(Rect::from_center_size(c, vec2(rad, rad) * 1.7), 0.0, marker)
                    }
                };
            }
        }
    }
    r.depth = depth;
    r.nest -= 1;
}

/// List and quote levels that indent; deeper ones keep the column (a11y-edge
/// AE-8).
pub(super) const NEST_MAX: usize = 6;

fn quote(ui: &mut egui::Ui, r: &mut R, inner: &[Block]) {
    let b = r.b;
    let w = ui.available_width();
    let deep = r.nest >= NEST_MAX;
    let room = if deep { 0.0 } else { b * 1.1 };
    r.nest += 1;
    let resp = ui.horizontal_top(|ui| {
        ui.add_space(room);
        ui.vertical(|ui| {
            ui.set_width((w - room).max(b * 4.0));
            blocks(ui, r, inner, true, 0.7);
        });
    });
    r.nest -= 1;
    if deep {
        return;
    }
    let rect = resp.response.rect;
    let bar = Rect::from_min_max(rect.min, pos2(rect.left() + 3.0, rect.bottom()));
    ui.painter()
        .rect_filled(bar, crate::style::QUOTE_BAR, r.pal.accent.0);
}

fn code_block(ui: &mut egui::Ui, r: &mut R, code: &str) {
    let b = r.b;
    let size = b * r.t.read_code_size;
    let mut job = LayoutJob::default();
    job.append(
        code,
        0.0,
        TextFormat {
            font_id: fonts::mono(size),
            color: r.pal.syntax.code.0,
            line_height: Some(size * r.t.code_line_height),
            ..Default::default()
        },
    );
    job.wrap.max_width = f32::INFINITY;
    let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let id = Id::unique(("read-code", r.doc_id, r.code_n));
    r.code_n += 1;
    let pad = Margin::symmetric((b * 1.0) as i8, (b * 0.8) as i8);
    // The card hangs into the margin as Live's does (drive V11).
    let hang = super::CODE_HANG;
    let w = ui.available_width() + hang;
    let frame = Frame::new()
        .fill(r.pal.code_bg.0)
        .corner_radius(crate::style::control(ui.visuals()))
        .inner_margin(pad)
        .outer_margin(Margin {
            left: -(hang as i8),
            ..Margin::ZERO
        })
        .show(ui, |ui| {
            ui.set_width(w - pad.sum().x);
            ui.horizontal_top(|ui| {
                // The code never runs under the Copy control: its width is reserved
                // (review 08 S2, review 03 S7).
                let view = ScrollArea::horizontal()
                    .id_salt(id)
                    .max_width(w - pad.sum().x - COPY_ROOM)
                    .auto_shrink([false, true])
                    .show(ui, |ui| show_galley(ui, r, galley, &[]));
                // A fade at the right edge says the block scrolls sideways.
                let hidden =
                    view.content_size.x - view.state.clamped_offset().x - view.inner_rect.width();
                if hidden > 1.0 {
                    let edge = view.inner_rect;
                    let fade = Rect::from_min_max(
                        pos2(edge.right() - 16.0, edge.top()),
                        edge.right_bottom(),
                    );
                    fade_right(ui.painter(), fade, r.pal.code_bg.0);
                }
            });
        });

    copy_control(ui, r, frame.response.rect, id, code);
}

/// A code block's own copy control, top right on its surface `area`.
fn copy_control(ui: &mut egui::Ui, r: &mut R, area: Rect, id: Id, code: &str) {
    let rect = Rect::from_min_size(
        pos2(area.right() - 56.0, area.top() + 4.0),
        vec2(52.0, 22.0),
    );
    let resp = ui
        .interact(rect, id.with("copy"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hot = resp.hovered() || resp.has_focus();
    let fill = if hot {
        r.pal.code_bg.0.lerp_to_gamma(r.pal.ink.0, 0.08)
    } else {
        r.pal.code_bg.0
    };
    ui.painter()
        .rect_filled(rect, crate::style::control(ui.visuals()), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Copy",
        FontId::proportional(12.5),
        if hot {
            r.pal.ink.0
        } else {
            r.pal.muted_on_code()
        },
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Copy code"));
    if resp.clicked() {
        *r.copied = Some(code.to_owned());
    }
}

/// Room kept free at the right of a code block for its Copy control.
const COPY_ROOM: f32 = 48.0;

/// Paints `rect` from transparent on the left to `color` on the right.
fn fade_right(painter: &egui::Painter, rect: Rect, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let clear = Color32::TRANSPARENT;
    mesh.colored_vertex(rect.left_top(), clear);
    mesh.colored_vertex(rect.right_top(), color);
    mesh.colored_vertex(rect.right_bottom(), color);
    mesh.colored_vertex(rect.left_bottom(), clear);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

/// Column widths for a table: natural widths when they fit; otherwise each
/// column keeps at least its longest word and shares the slack in proportion
/// to how much it wants. Returns the widths and whether cells must wrap. When
/// even the longest words do not fit, columns keep their natural width (up to
/// `cap`) and the table scrolls sideways (review 08 M1).
fn table_widths(natural: &[f32], min: &[f32], avail: f32, cap: f32) -> (Vec<f32>, bool) {
    let total: f32 = natural.iter().sum();
    if total <= avail {
        return (natural.to_vec(), false);
    }
    let floor: f32 = min.iter().sum();
    if floor > avail {
        let w = natural.iter().zip(min).map(|(n, m)| n.min(cap).max(*m));
        return (w.collect(), true);
    }
    let want: f32 = natural.iter().zip(min).map(|(n, m)| n - m).sum();
    let share = (avail - floor) / want.max(1.0);
    let w = natural.iter().zip(min).map(|(n, m)| m + (n - m) * share);
    (w.collect(), true)
}

/// Whether a cell reads as a number: an optional sign or currency, a figure,
/// figures and separators, then at most one short unit ("38 ms", "-3.5%",
/// "$12"). A word first ("Phase 2", "FTS5") is text (R-Q11).
fn numeric(cell: &str) -> bool {
    let t = cell.trim().trim_start_matches([
        '-', '+', '\u{2212}', '~', '<', '>', '\u{b1}', '$', '\u{20ac}', '\u{a3}', '\u{a5}',
    ]);
    if !t.starts_with(|c: char| c.is_ascii_digit()) {
        return false;
    }
    let unit = t.trim_start_matches(|c: char| c.is_ascii_digit() || ".,%:/".contains(c));
    let unit = unit.trim();
    !unit.contains(char::is_whitespace) && unit.chars().count() <= 5
}

/// An empty cell, or one holding only a placeholder for a missing value
/// (R-Q18): it counts neither for nor against numbers.
fn blank(cell: &str) -> bool {
    let c = cell.trim().to_ascii_lowercase();
    ["", "n/a", "-", "\u{2013}", "\u{2014}", "?", "tbd", "none"].contains(&c.as_str())
}

/// Whether a column's non-blank body cells are mostly numbers (R-Q11).
fn mostly_numeric<'a>(cells: impl IntoIterator<Item = &'a str>) -> bool {
    let (mut all, mut num) = (0, 0);
    for c in cells.into_iter().filter(|c| !blank(c)) {
        all += 1;
        num += numeric(c) as usize;
    }
    2 * num > all
}

/// The alignment a column is drawn with: its delimiter's when it has one;
/// otherwise right for a column of numbers, unless the setting says to follow
/// the Markdown as written, and left for text (R-Q16).
fn column_align(md: Align, numeric: bool, setting: TableNumberAlign) -> Align {
    match md {
        Align::None if numeric && setting == TableNumberAlign::Auto => Align::Right,
        Align::None => Align::Left,
        a => a,
    }
}

/// A table's rules over the page: the header's and the body's. The header
/// holds the marks' 3:1 (R-Q2); body rules are lighter but hold 3:1 in High
/// contrast (drive test R11 (e)).
fn table_rules(pal: &Palette) -> (Color32, Color32) {
    let over = |a: f32| pal.page.0.lerp_to_gamma(pal.mark(), a);
    (over(1.0), over(0.6))
}

/// Gives the room a wrapped column does not use (`used` of `widths`) to the
/// columns still short of their `natural` width, in proportion to how much
/// each wants (drive test R11 (g)).
fn give_back(widths: &mut [f32], natural: &[f32], used: &[f32]) {
    let n = widths.len();
    // A column wrapping into less than its width keeps its lines at `used`.
    let spare: Vec<f32> = (0..n).map(|c| (widths[c] - used[c]).max(0.0)).collect();
    let want: Vec<f32> = (0..n)
        .map(|c| match spare[c] > 0.5 {
            true => 0.0,
            false => (natural[c] - widths[c]).max(0.0),
        })
        .collect();
    let (wanted, free) = (want.iter().sum::<f32>(), spare.iter().sum::<f32>());
    if wanted < 0.5 || free < 0.5 {
        return;
    }
    let given = wanted.min(free);
    for c in 0..n {
        widths[c] += want[c] / wanted * given - spare[c] / free * given;
    }
}

/// Draws a horizontal rule `px` physical pixels thick on the pixel grid, so
/// it is crisp at any scale (drive test R11 (d)).
fn crisp_rule(p: &egui::Painter, x: egui::Rangef, y: f32, px: f32, color: Color32) {
    let ppp = p.pixels_per_point();
    let mut y = (y * ppp).round();
    if px % 2.0 == 1.0 {
        y += 0.5;
    }
    p.hline(x, y / ppp, Stroke::new(px / ppp, color));
}

/// A wrapped cell's galley with each line moved to `align` within the
/// widest, so a centred or right cell aligns every line (drive test R8).
fn align_lines(g: Arc<Galley>, align: Align) -> Arc<Galley> {
    if matches!(align, Align::Left | Align::None) || g.rows.len() < 2 {
        return g;
    }
    let mut g = (*g).clone();
    let ink = |r: &egui::epaint::text::PlacedRow| {
        (r.row.glyphs.iter().rev())
            .find(|gl| !gl.chr.is_whitespace())
            .map_or(0.0, |gl| gl.max_x())
    };
    let w = g.rows.iter().map(ink).fold(0.0, f32::max);
    for r in &mut g.rows {
        let room = w - ink(r);
        r.pos.x += match align {
            Align::Center => (room / 2.0).round(),
            _ => room,
        };
    }
    Arc::new(g)
}

fn table(ui: &mut egui::Ui, r: &mut R, aligns: &[Align], head: &[Cell], rows: &[Vec<Cell>]) {
    let b = r.b;
    let ncols = aligns.len().max(head.len());
    if ncols == 0 {
        return;
    }
    let (px, py) = (b * 0.7, b * 0.4);
    // The first column's text sits on the text edge, as the body does (R11 (c)).
    let pad = |c: usize| if c == 0 { px } else { 2.0 * px };
    let left = |c: usize| if c == 0 { 0.0 } else { px };
    let avail = ui.available_width();
    let (ink, lh) = (r.pal.ink.0, r.t.body_line_height);
    // Which columns are numbers (R-Q11): per column, and fixed while one of
    // its cells is edited.
    let numeric: Vec<bool> = match r.frozen.take().filter(|f| f.len() == ncols) {
        Some(f) => f,
        None => (0..ncols)
            .map(|c| {
                let texts: Vec<String> = rows.iter().map(|row| plain(row.get(c))).collect();
                mostly_numeric(texts.iter().map(String::as_str))
            })
            .collect(),
    };
    // Their figures are the interface face's lining ones when the reading
    // face's are old-style (R-Q11); they line up on the right unless the
    // delimiter says otherwise (R-Q16).
    let switch = r.t.table_figures == TableFigures::Auto && fonts::old_style(ui.ctx());
    let lining: Vec<bool> = numeric.iter().map(|n| switch && *n).collect();
    let aligns: Vec<Align> = (0..ncols)
        .map(|c| {
            let md = aligns.get(c).copied().unwrap_or(Align::None);
            column_align(md, numeric[c], r.t.table_number_align)
        })
        .collect();
    // A bold or italic cell keeps the reading face: the interface face has
    // no bold loaded (R-Q11).
    let base = |bold: bool, cell: Option<&Cell>, c: usize| Base {
        size: b,
        bold,
        italic: false,
        color: ink,
        lh,
        lining: !bold && lining[c] && !cell.is_some_and(styled),
    };
    let lay = |ui: &egui::Ui, r: &R, row: &[Cell], c: usize, bold: bool, wrap: f32| {
        let (cell, base) = (row.get(c), base(bold, row.get(c), c));
        let (mut job, links) = layout_job(r, cell.map_or(&[][..], |c| c), base);
        job.wrap.max_width = wrap;
        let g = ui.ctx().fonts_mut(|f| {
            super::seat_code(&mut job, f);
            f.layout_job(job)
        });
        match base.lining {
            true => (seat_lining(ui.ctx(), g, b, lh), links),
            false => (g, links),
        }
    };
    let lines: Vec<(bool, &[Cell])> = std::iter::once((true, head))
        .chain(rows.iter().map(|row| (false, row.as_slice())))
        .collect();

    let mut natural = vec![0.0f32; ncols];
    let mut min = vec![0.0f32; ncols];
    for (bold, row) in &lines {
        for c in 0..ncols {
            let (g, _) = lay(ui, r, row, c, *bold, f32::INFINITY);
            natural[c] = natural[c].max(g.size().x + pad(c));
            let word = longest_word(ui, r, row.get(c), base(*bold, row.get(c), c));
            min[c] = min[c].max(word + pad(c));
            // A column of numbers keeps its header on one line, so a long
            // cell elsewhere never folds it (drive F13).
            if *bold && numeric[c] {
                min[c] = min[c].max(g.size().x + pad(c));
            }
        }
    }
    // An empty column keeps room for its cell editor (drive test R6).
    for c in 0..ncols {
        natural[c] = natural[c].max(pad(c) + b);
        min[c] = min[c].max(pad(c) + b);
    }
    let (mut widths, wrap) = table_widths(&natural, &min, avail, b * 20.0);
    let wrap_at = |widths: &[f32], c: usize| match wrap {
        true => (widths[c] - pad(c)).max(b),
        false => f32::INFINITY,
    };
    if wrap {
        // Twice: a column given room may wrap shorter and have more to give.
        for _ in 0..2 {
            let mut used = vec![0.0f32; ncols];
            for (bold, row) in &lines {
                for (c, u) in used.iter_mut().enumerate() {
                    let (g, _) = lay(ui, r, row, c, *bold, wrap_at(&widths, c));
                    *u = u.max(g.size().x + pad(c));
                }
            }
            give_back(&mut widths, &natural, &used);
        }
    }
    let table_w = widths.iter().sum::<f32>();
    let (head_rule, rule) = table_rules(r.pal);
    let close = !r.rule_after;
    let draw = |ui: &mut egui::Ui, r: &mut R| {
        for (n, (bold, row)) in lines.iter().enumerate() {
            let cells: Vec<_> = (0..ncols)
                .map(|c| lay(ui, r, row, c, *bold, wrap_at(&widths, c)))
                .collect();
            // An empty row is still a line tall (drive test R5).
            let tallest = (cells.iter().map(|(g, _)| g.size().y)).fold(b * lh, f32::max);
            let size = vec2(table_w, tallest + 2.0 * py);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut x = rect.left();
            for (c, (g, links)) in cells.into_iter().enumerate() {
                let area = Rect::from_x_y_ranges(x..=x + widths[c], rect.y_range());
                r.cells.push((n, c, area));
                let inner = widths[c] - pad(c);
                let align = aligns[c];
                let g = align_lines(g, align);
                let dx = match align {
                    Align::Left | Align::None => 0.0,
                    Align::Center => (inner - g.size().x) / 2.0,
                    Align::Right => inner - g.size().x,
                };
                let at = pos2(x + left(c) + dx.max(0.0), rect.top() + py);
                // A child ui, so placing a cell never moves the parent's cursor.
                let mut child =
                    ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(at, g.size())));
                show_galley(&mut child, r, g, &links);
                x += widths[c];
            }
            // Whole pixels: 2 under the header, 1 between rows and under the
            // last unless a thematic break follows (review 08 P3, R11 (f)).
            let span = egui::Rangef::new(rect.left(), rect.left() + table_w);
            if n == 0 {
                crisp_rule(ui.painter(), span, rect.bottom(), 2.0, head_rule);
            } else if n + 1 < lines.len() || close {
                crisp_rule(ui.painter(), span, rect.bottom(), 1.0, rule);
            }
        }
    };
    r.cells.clear();
    r.numeric = numeric;
    r.lining = lining.clone();
    r.aligns = aligns.clone();
    r.table_wide = table_w > avail + 0.5;
    if r.table_wide {
        // Sideways, in editable Read too (drive test R7); the mouse drag
        // stays with the text there, the wheel and the bar scroll.
        let id = Id::unique(("read-table", r.doc_id, r.table_n));
        let view = ScrollArea::horizontal()
            .id_salt(id)
            .auto_shrink([false, true])
            .show(ui, |ui| ui.vertical(|ui| draw(ui, r)));
        // A fade at the right edge says it scrolls, as code does (R-B3).
        let hidden = view.content_size.x - view.state.clamped_offset().x - view.inner_rect.width();
        if hidden > 1.0 {
            let edge = view.inner_rect;
            let fade =
                Rect::from_min_max(pos2(edge.right() - 16.0, edge.top()), edge.right_bottom());
            fade_right(ui.painter(), fade, r.pal.page.0);
        }
    } else {
        draw(ui, r);
    }
    r.table_n += 1;
}

/// Width of the widest word in a cell, the narrowest it can wrap to without
/// breaking a word.
fn longest_word(ui: &egui::Ui, r: &R, cell: Option<&Cell>, base: Base) -> f32 {
    let Some(cell) = cell else { return 0.0 };
    let mut widest = 0.0f32;
    for i in cell {
        let Inline::Text(t, st) = i else { continue };
        let (job, _) = layout_job(r, std::slice::from_ref(i), base);
        let font = job.sections.first().map(|s| s.format.font_id.clone());
        let Some(font) = font else { continue };
        let _ = st;
        for word in t.split_whitespace() {
            let w = ui.ctx().fonts_mut(|f| {
                f.layout_no_wrap(word.to_owned(), font.clone(), Color32::WHITE)
                    .size()
                    .x
            });
            widest = widest.max(w);
        }
    }
    widest
}

/// Inline content: text runs become wrapped, selectable galleys; images sit on
/// their own rows.
fn rich(ui: &mut egui::Ui, r: &mut R, inl: &[Inline], base: Base) {
    let blank = |run: &[Inline]| {
        run.iter().all(|i| match i {
            Inline::Text(t, _) => t.trim().is_empty(),
            Inline::Break => true,
            _ => false,
        })
    };
    let alone = inl
        .iter()
        .filter(|i| !blank(std::slice::from_ref(*i)))
        .count()
        == 1;
    let mut run: Vec<Inline> = Vec::new();
    let flush = |ui: &mut egui::Ui, r: &mut R, run: &mut Vec<Inline>| {
        if !blank(run) {
            let (mut job, links) = layout_job(r, run, base);
            ui.fonts_mut(|f| super::seat_code(&mut job, f));
            job.wrap.max_width = ui.available_width();
            let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
            show_galley(ui, r, galley, &links);
        }
        run.clear();
    };
    for i in inl {
        let Inline::Image { alt, src, link } = i else {
            run.push(i.clone());
            continue;
        };
        let loads = model::resolve_image(src, r.dir).is_some_and(|p| r.images.dims(&p).is_some());
        if loads || alone {
            flush(ui, r, &mut run);
            image(ui, r, alt, src, base);
        } else {
            // An image that cannot show, inside a line (a badge): its alt text
            // stays in the line, with the link around it (review 03 S5).
            let style = model::Style {
                link: link.clone(),
                ..Default::default()
            };
            run.push(Inline::Text(alt.clone(), style));
        }
    }
    flush(ui, r, &mut run);
}

/// A link: the char range it covers in a galley and where it goes.
type Link = (std::ops::Range<usize>, String);

fn layout_job(r: &R, inl: &[Inline], base: Base) -> (LayoutJob, Vec<Link>) {
    let syn = &r.pal.syntax;
    let mut job = LayoutJob::default();
    let mut links = Vec::new();
    let mut chars = 0;
    for i in inl {
        let (text, st) = match i {
            Inline::Text(t, st) => (t.as_str(), Some(st)),
            Inline::Break => ("\n", None),
            _ => continue,
        };
        let mut f = TextFormat {
            font_id: text_font(base, base.bold, base.italic),
            color: base.color,
            line_height: Some(base.size * base.lh),
            ..Default::default()
        };
        if let Some(st) = st {
            let bold = base.bold || st.strong || (st.emphasis && !r.t.italics);
            let italic = (base.italic || st.emphasis) && r.t.italics;
            f.font_id = if st.code {
                fonts::mono(base.size * r.t.read_code_size)
            } else {
                text_font(base, bold, italic)
            };
            if st.code {
                f.color = syn.code.0;
                f.background = r.pal.code_bg.0;
            } else if st.strong && !base.bold {
                f.color = syn.strong.0;
            } else if st.emphasis && !base.italic {
                f.color = syn.emphasis.0;
            }
            if let Some(url) = &st.link {
                f.color = syn.link.0;
                f.underline = link_mark(syn.link.0);
                let n = text.chars().count();
                links.push((chars..chars + n, url.clone()));
            }
            if st.strike {
                f.strikethrough = Stroke::new(1.0, f.color);
            }
        }
        chars += text.chars().count();
        job.append(text, 0.0, f);
    }
    super::space_out(&mut job, &r.t, r.b);
    (job, links)
}

/// The face for text over `base`: the interface face in a lining cell,
/// else the reading face (R-Q11).
fn text_font(base: Base, bold: bool, italic: bool) -> FontId {
    match base.lining && !bold && !italic {
        true => lining_font(base.size),
        false => body_font(base.size, bold, italic),
    }
}

/// The interface face at reading size `size`, for its lining figures
/// (R-Q11): measurement, the drawn cell and the cell editor all use it.
pub(crate) fn lining_font(size: f32) -> FontId {
    FontId::proportional(size * LINING_SCALE)
}

/// Taste, untested: the interface face a little under the reading size, so
/// its larger x-height does not outweigh the serif beside it; its figures
/// then stand just under the serif's capitals (R-Q11).
const LINING_SCALE: f32 = 0.95;

/// Moves a lining cell's lines onto the reading face's baseline, where the
/// cells beside it sit (R-Q11).
pub(crate) fn seat_lining(ctx: &egui::Context, g: Arc<Galley>, size: f32, lh: f32) -> Arc<Galley> {
    let baseline = |font_id: FontId| {
        let f = TextFormat {
            font_id,
            line_height: Some(size * lh),
            ..Default::default()
        };
        let g = ctx.fonts_mut(|f2| f2.layout_job(LayoutJob::single_section("0".into(), f)));
        let row = &g.rows[0];
        row.pos.y + row.row.glyphs.first().map_or(0.0, |gl| gl.pos.y)
    };
    let dy = baseline(body_font(size, false, false)) - baseline(lining_font(size));
    if dy.abs() < 0.01 {
        return g;
    }
    let mut g = (*g).clone();
    for r in &mut g.rows {
        r.pos.y += dy;
    }
    Arc::new(g)
}

/// A cell's text without its styling.
fn plain(cell: Option<&Cell>) -> String {
    let text = |i: &Inline| match i {
        Inline::Text(t, _) => t.clone(),
        _ => " ".into(),
    };
    cell.map_or(String::new(), |c| c.iter().map(text).collect())
}

/// Whether a cell holds bold or italic text.
fn styled(cell: &Cell) -> bool {
    cell.iter()
        .any(|i| matches!(i, Inline::Text(_, st) if st.strong || st.emphasis))
}

fn body_font(size: f32, bold: bool, italic: bool) -> FontId {
    let fam = match (bold, italic) {
        (false, false) => fonts::BODY,
        (true, false) => return fonts::body_bold(size),
        (false, true) => fonts::BODY_ITALIC,
        (true, true) => fonts::BODY_BOLD_ITALIC,
    };
    FontId::new(size, fonts::family(fam))
}

/// Shows a galley as a selectable label; links get a hand cursor, their URL on
/// hover, and open in the browser on click.
fn show_galley(ui: &mut egui::Ui, r: &R, galley: Arc<Galley>, links: &[Link]) {
    if r.inert {
        let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
        paint_link_lines(ui.painter(), &galley, rect.min);
        ui.painter().galley(rect.min, galley, r.pal.ink.0);
        return;
    }
    let label = egui::Label::new(galley).selectable(true);
    let (pos, galley, resp) = label.layout_in_ui(ui);
    let hit = resp
        .hover_pos()
        .filter(|_| !links.is_empty())
        .and_then(|p| {
            // Only over the glyphs, not the blank end of a line.
            let ci = super::char_at(&galley, p - pos)?;
            links.iter().find(|(range, _)| range.contains(&ci))
        });
    let resp = match hit {
        Some((_, url)) => {
            let resp = resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text_at_pointer(url.as_str());
            if resp.clicked() && is_web(url) {
                ui.ctx().open_url(OpenUrl::new_tab(url));
            }
            resp
        }
        None => resp,
    };
    paint_link_lines(ui.painter(), &galley, pos);
    LabelSelectionState::label_text_selection(ui, &resp, pos, galley, r.pal.ink.0, Stroke::NONE);
}

/// Marks link text for `paint_link_lines` (R-Q4e). A zero-width stroke is one
/// epaint skips, so the format carries the colour without epaint drawing it at
/// the font box bottom, under the descenders (R-Q4h).
pub(crate) fn link_mark(color: Color32) -> Stroke {
    Stroke::new(0.0, color)
}

/// Read's link underlines, relative to the galley: start, end and colour. They
/// are solid, in the full link colour, about a tenth of the text size below
/// the baseline.
pub(crate) fn link_lines(galley: &Galley) -> Vec<(Pos2, Pos2, Color32)> {
    let sections = &galley.job.sections;
    let mut out: Vec<(Pos2, Pos2, Color32)> = Vec::new();
    // Glyphs follow the text in order, so a byte count finds each one's section.
    let (mut byte, mut si) = (0usize, 0usize);
    for placed in &galley.rows {
        let mut open = false;
        for g in &placed.row.glyphs {
            while si + 1 < sections.len() && sections[si].byte_range.end.0 <= byte {
                si += 1;
            }
            byte += g.chr.len_utf8();
            let Some(f) = sections.get(si).map(|s| &s.format) else {
                continue;
            };
            let u = f.underline;
            if u.width != 0.0 || u.color == Color32::TRANSPARENT || g.advance_width == 0.0 {
                open = false;
                continue;
            }
            let drop = (f.font_id.size * 0.1).max(1.5);
            let y = (placed.pos.y + g.pos.y + drop).round() + 0.5;
            let x0 = placed.pos.x + g.pos.x;
            let x1 = x0 + g.advance_width;
            match out.last_mut() {
                Some(l) if open && l.2 == u.color && l.0.y == y => l.1.x = x1,
                _ => out.push((pos2(x0, y), pos2(x1, y), u.color)),
            }
            open = true;
        }
        if placed.ends_with_newline {
            byte += 1;
        }
    }
    out
}

/// `paint_link_lines` for a whole-document galley: the lines are worked out
/// once per galley, so an idle frame does not walk the text again (R-A1).
pub(crate) fn paint_link_lines_cached(
    ui: &egui::Ui,
    id: Id,
    p: &egui::Painter,
    galley: &Arc<Galley>,
    at: Pos2,
) {
    type Lines = Arc<Vec<(Pos2, Pos2, Color32)>>;
    let key = Arc::as_ptr(galley) as usize;
    let id = id.with("link-lines");
    let lines = match ui.data(|d| d.get_temp::<(usize, Lines)>(id)) {
        Some((k, lines)) if k == key => lines,
        _ => {
            let lines: Lines = Arc::new(link_lines(galley));
            ui.data_mut(|d| d.insert_temp(id, (key, lines.clone())));
            lines
        }
    };
    for (a, b, color) in lines.iter() {
        p.line_segment(
            [at + a.to_vec2(), at + b.to_vec2()],
            Stroke::new(1.0, *color),
        );
    }
}

/// Draws `link_lines` for a galley shown at `at`.
pub(crate) fn paint_link_lines(p: &egui::Painter, galley: &Galley, at: Pos2) {
    for (a, b, color) in link_lines(galley) {
        p.line_segment(
            [at + a.to_vec2(), at + b.to_vec2()],
            Stroke::new(1.0, color),
        );
    }
}
/// Links the browser can open. Relative links to other files are not followed.
fn is_web(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    u.starts_with("http://") || u.starts_with("https://") || u.starts_with("mailto:")
}

/// An image that cannot show: its alt text in a quiet frame, named as an
/// image so it does not read as emphasis (review 08 S5). Hover shows the source.
fn placeholder(ui: &mut egui::Ui, r: &mut R, alt: &str, src: &str, remote: bool, base: Base) {
    let lead = if remote { "Remote image" } else { "Image" };
    let text = if alt.is_empty() {
        format!("{lead}: {src}")
    } else {
        format!("{lead}: {alt}")
    };
    let size = base.size * 0.9;
    let mut job = LayoutJob::default();
    job.append(
        &text,
        0.0,
        TextFormat {
            font_id: body_font(size, false, false),
            color: r.pal.muted.0,
            line_height: Some(size * r.t.body_line_height),
            ..Default::default()
        },
    );
    job.wrap.max_width = ui.available_width() - 22.0;
    let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let frame = Frame::new()
        .stroke(Stroke::new(1.0, r.pal.muted.0.gamma_multiply(0.35)))
        .corner_radius(crate::style::control(ui.visuals()))
        .inner_margin(Margin::symmetric(
            crate::style::S3 as i8,
            crate::style::S2 as i8,
        ))
        .show(ui, |ui| show_galley(ui, r, galley, &[]));
    frame.response.on_hover_text(src);
}

fn image(ui: &mut egui::Ui, r: &mut R, alt: &str, src: &str, base: Base) {
    let path = model::resolve_image(src, r.dir);
    let dims = path.as_deref().and_then(|p| r.images.dims(p));
    let remote =
        src.contains("://") || src.trim_start().starts_with("//") || src.starts_with("data:");
    let (Some(path), Some(dims)) = (path, dims) else {
        placeholder(ui, r, alt, src, remote, base);
        return;
    };
    // Laid out from the header; decoded only when on screen (R-B2).
    let size = images::fit(dims, ui.available_width());
    ui.add_space(r.b * 0.3);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let ppp = ui.ctx().pixels_per_point();
        let px = [(size.x * ppp).round() as u32, (size.y * ppp).round() as u32];
        // shortcut: decodes on the UI thread the first frame the image is on
        // screen; move to a thread if large photos stutter.
        if let Some(tex) = r.images.texture(ui.ctx(), &path, px) {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
        }
    }
    if !alt.is_empty() {
        resp.on_hover_text(alt);
    }
    ui.add_space(r.b * 0.3);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    /// Draws `text` in Read mode for a few frames on a thread with `stack`
    /// bytes, headless, as if saved at `path`, and returns the size of every
    /// texture uploaded besides the font atlas.
    fn render_at(text: String, path: Option<PathBuf>, stack: usize) -> Vec<[usize; 2]> {
        render_full(text, path, stack, 900.0).0
    }

    /// Also returns the screen rect of every text shape in the last frame.
    fn render_full(
        text: String,
        path: Option<PathBuf>,
        stack: usize,
        width: f32,
    ) -> (Vec<[usize; 2]>, Vec<Rect>) {
        let (uploads, shapes) = render_shapes(text, path, stack, width);
        let texts = (shapes.into_iter())
            .filter_map(|(clip, s)| match s {
                // Only what is visible: scrolled text is clipped.
                egui::Shape::Text(t) if !t.galley.is_empty() => {
                    Some(t.visual_bounding_rect().intersect(clip))
                }
                _ => None,
            })
            .collect();
        (uploads, texts)
    }

    /// Every shape of the last frame, flattened, with its clip rect.
    fn render_shapes(
        text: String,
        path: Option<PathBuf>,
        stack: usize,
        width: f32,
    ) -> (Vec<[usize; 2]>, Vec<(Rect, egui::Shape)>) {
        render_in(text, path, stack, width, None)
    }

    /// As `render_shapes`, drawn in the reading family `body`.
    fn render_in(
        text: String,
        path: Option<PathBuf>,
        stack: usize,
        width: f32,
        body: Option<crate::fonts::Found>,
    ) -> (Vec<[usize; 2]>, Vec<(Rect, egui::Shape)>) {
        render_fonts(text, path, stack, width, body, None)
    }

    /// As `render_in`, with the code family `mono` too.
    fn render_fonts(
        text: String,
        path: Option<PathBuf>,
        stack: usize,
        width: f32,
        body: Option<crate::fonts::Found>,
        mono: Option<crate::fonts::Found>,
    ) -> (Vec<[usize; 2]>, Vec<(Rect, egui::Shape)>) {
        std::thread::Builder::new()
            .stack_size(stack)
            .spawn(move || {
                let ctx = egui::Context::default();
                let input = || egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 700.0))),
                    ..Default::default()
                };
                crate::fonts::install(&ctx, body.as_ref(), mono.as_ref());
                ctx.run_ui(input(), |_| {}).textures_delta.clear();
                let mut doc = Document::new_untitled(crate::doc::Mode::Read);
                doc.text = text;
                doc.path = path;
                let mut uploads = Vec::new();
                let settings = crate::settings::Settings::default();
                let pal = crate::theme::builtin(&settings.theme);
                let mut toast = crate::toast::Toast::default();
                let mut texts = Vec::new();
                for _ in 0..3 {
                    let mut out = ctx.run_ui(input(), |ui| {
                        let mut env = Env {
                            pal: &pal,
                            settings: &settings,
                            toast: &mut toast,
                            find_highlight: None,
                            find_scroll: false,
                        };
                        show(ui, &mut doc, &mut env);
                    });
                    for (id, deltas) in &out.textures_delta.set {
                        if *id != egui::TextureId::Managed(0) {
                            uploads.extend(deltas.iter().map(|d| d.image.resolution()));
                        }
                    }
                    out.textures_delta.clear();
                    texts.clear();
                    let mut shapes: Vec<(Rect, egui::Shape)> = out
                        .shapes
                        .iter()
                        .map(|c| (c.clip_rect, c.shape.clone()))
                        .collect();
                    while let Some((clip, s)) = shapes.pop() {
                        match s {
                            egui::Shape::Vec(v) => shapes.extend(v.into_iter().map(|s| (clip, s))),
                            s => texts.push((clip, s)),
                        }
                    }
                }
                (uploads, texts)
            })
            .unwrap()
            .join()
            .unwrap()
    }

    /// Review 03 N7: a list number sits on its item's baseline, not on the
    /// line's center ("1." and "Item" have no descenders, so their ink
    /// bottoms are the baseline).
    #[test]
    fn list_numbers_sit_on_the_text_baseline() {
        let (_, texts) = render_full("1. Item\n2. Item\n".into(), None, 8 << 20, 900.0);
        let mut by_x = texts.clone();
        by_x.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
        let marker = by_x[0];
        let item = by_x
            .iter()
            .find(|t| t.min.x > marker.max.x && (t.center().y - marker.center().y).abs() < 10.0)
            .expect("no item text beside the number");
        let off = (marker.max.y - item.max.y).abs();
        assert!(
            off < 0.6,
            "the number sits {off} px off its item's baseline"
        );
    }

    /// Review 03 S9: one long top-level list is culled item by item, not
    /// drawn whole on every frame it touches the viewport.
    #[test]
    fn a_long_list_draws_only_the_items_in_view() {
        let text: String = (1..=3000).map(|i| format!("{i}. item {i}\n")).collect();
        let (_, texts) = render_full(text, None, 8 << 20, 900.0);
        let off = texts.iter().filter(|r| !r.is_positive()).count();
        assert!(off < 40, "{off} of {} texts drawn off screen", texts.len());
    }

    fn render(text: String, stack: usize) {
        render_at(text, None, stack);
    }

    const WIDE_TABLE: &str = "| Column one | Column two | A rather long header | Fourth column | Fifth | Sixth column here | Seventh column title |\n|:--|:-:|--:|--|--|--|--|\n| short | centered text | right aligned value | more words in this cell | x | a cell with<br>a break | the last cell of the row |\n| a | b | c | d | e | f | g |\n";

    /// Pairs of text rects that overlap by more than a pixel.
    fn overlaps(texts: &[Rect]) -> Vec<(Rect, Rect)> {
        let mut out = Vec::new();
        for (i, a) in texts.iter().enumerate() {
            for b in &texts[i + 1..] {
                if a.shrink(1.0).intersects(b.shrink(1.0)) {
                    out.push((*a, *b));
                }
            }
        }
        out
    }

    /// R-Q11: the ruling's cases.
    #[test]
    fn numbers_are_told_from_text() {
        for n in ["38 ms", "1,024", "-3.5%", "$12", "94%", " 11 ms "] {
            assert!(numeric(n), "{n:?} is a number");
        }
        for t in ["FTS5", "Phase 2", "Prefix (deplo*)", "", "  "] {
            assert!(!numeric(t), "{t:?} is text");
        }
        assert!(mostly_numeric(["38 ms", "52 ms", "61 ms"]));
        assert!(mostly_numeric(["38 ms", "", "n/a", "61 ms"]));
        assert!(!mostly_numeric([
            "Single word",
            "Phrase",
            "Prefix (deplo*)"
        ]));
        // R-Q18 revised this guard's example from ["38 ms", "n/a"]: a
        // placeholder is a blank now; half is still not most.
        assert!(!mostly_numeric(["38 ms", "Phase 2"]), "half is not most");
        assert!(mostly_numeric(["38 ms", "n/a"]), "a placeholder is a blank");
        assert!(mostly_numeric([
            "38 ms", "\u{2014}", "?", "TBD", "-", "N/A", "\u{2013}", "None"
        ]));
        assert!(
            !mostly_numeric(["n/a", "-"]),
            "placeholders alone are not numbers"
        );
        assert!(!mostly_numeric(["38 ms", "none yet"]), "whole cells only");
        assert!(!mostly_numeric(["", ""]), "an empty column is not numeric");
    }

    /// R-Q16: a column of numbers with no alignment of its own lines up on
    /// the right; an alignment written in the file always wins.
    #[test]
    fn a_column_of_numbers_with_no_alignment_is_right_aligned() {
        use TableNumberAlign::{Auto, Markdown};
        assert_eq!(column_align(Align::None, true, Auto), Align::Right);
        assert_eq!(column_align(Align::Left, true, Auto), Align::Left);
        assert_eq!(column_align(Align::Center, true, Auto), Align::Center);
        assert_eq!(column_align(Align::None, false, Auto), Align::Left);
        assert_eq!(column_align(Align::None, true, Markdown), Align::Left);
    }

    /// R-Q11: in a serif with old-style figures, a column of numbers draws in
    /// the interface face, its words column stays in the reading face, and
    /// both sit on one baseline across the row.
    #[cfg(windows)]
    #[test]
    fn table_numbers_take_lining_figures_on_the_row_baseline() {
        use crate::fonts::{BODY_CANDIDATES, font_dirs, locate};
        let serif = (locate(BODY_CANDIDATES, &font_dirs()).into_iter())
            .find(|f| f.name == "Constantia")
            .expect("Constantia, the default reading face, is installed");
        let md = "| Query | Old |\n|---|---|\n| Single word | 38 ms |\n| Phrase | 52 ms |\n";
        let (_, shapes) = render_in(md.into(), None, 8 << 20, 700.0, Some(serif));
        let cell = |text: &str| {
            let t = text_shapes(&shapes)
                .into_iter()
                .find(|t| t.galley.text() == text)
                .unwrap_or_else(|| panic!("{text:?} drawn"));
            let row = &t.galley.rows[0];
            let baseline = t.pos.y + row.pos.y + row.row.glyphs[0].pos.y;
            (
                t.galley.job.sections[0].format.font_id.family.clone(),
                baseline,
            )
        };
        let (words, words_y) = cell("Single word");
        let (num, num_y) = cell("38 ms");
        assert_eq!(words, crate::fonts::family(crate::fonts::BODY));
        assert_eq!(num, egui::FontFamily::Proportional);
        assert!(
            (words_y - num_y).abs() < 0.5,
            "baselines {words_y} and {num_y}"
        );
    }

    /// Final review H2: inline code in a table cell sits on the cell's
    /// baseline, as it does in body prose, in either reading face.
    #[test]
    fn inline_code_in_a_table_cell_shares_the_baseline() {
        use crate::fonts;
        use crate::settings::ReadingFace;
        let avail = fonts::Available::scan();
        let mono = fonts::pick(&avail.mono, None).cloned();
        for face in [ReadingFace::Serif, ReadingFace::Sans] {
            let Some(body) = fonts::reading(&avail.body, &avail.sans, face, None).cloned() else {
                continue;
            };
            let md = "| Query |\n|---|\n| Prefix (`deplo*`) |\n";
            let (_, shapes) =
                render_fonts(md.into(), None, 8 << 20, 700.0, Some(body), mono.clone());
            let t = text_shapes(&shapes)
                .into_iter()
                .find(|t| t.galley.text() == "Prefix (deplo*)")
                .expect("the cell is drawn");
            let g = &t.galley.rows[0].row.glyphs;
            let (p, d) = (g[0].pos.y, g[8].pos.y);
            assert!((p - d).abs() <= 0.5, "{face:?}: prose {p} vs code {d}");
        }
    }

    #[test]
    fn table_widths_keep_words_whole() {
        // Fits: natural widths, no wrapping.
        assert_eq!(
            table_widths(&[100.0, 50.0], &[40.0, 20.0], 200.0, 300.0),
            (vec![100.0, 50.0], false)
        );
        // Shrinks the slack only, never below the longest word.
        let (w, wrap) = table_widths(&[100.0, 50.0], &[40.0, 20.0], 90.0, 300.0);
        assert!(wrap);
        assert!((w.iter().sum::<f32>() - 90.0).abs() < 0.01, "{w:?}");
        assert!(w[0] >= 40.0 && w[1] >= 20.0, "{w:?}");
        // Words alone overflow: keep them whole and scroll.
        let (w, _) = table_widths(&[100.0, 50.0], &[40.0, 20.0], 50.0, 300.0);
        assert!(
            w[0] >= 40.0 && w[1] >= 20.0 && w.iter().sum::<f32>() > 50.0,
            "{w:?}"
        );
    }

    /// A table's horizontal rules in the last frame: (y, x range, stroke).
    fn rules(shapes: &[(Rect, egui::Shape)]) -> Vec<(f32, egui::Rangef, Stroke)> {
        let mut out: Vec<_> = (shapes.iter())
            .filter_map(|(_, s)| match s {
                egui::Shape::LineSegment {
                    points: [a, b],
                    stroke,
                } if a.y == b.y => Some((a.y, egui::Rangef::new(a.x, b.x), *stroke)),
                _ => None,
            })
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    fn text_shapes(shapes: &[(Rect, egui::Shape)]) -> Vec<&egui::epaint::TextShape> {
        (shapes.iter())
            .filter_map(|(_, s)| match s {
                egui::Shape::Text(t) if !t.galley.is_empty() => Some(t),
                _ => None,
            })
            .collect()
    }

    /// a11y-edge AE-8: deep lists and quotes stop indenting after six
    /// levels, and stop adding quote bars.
    #[test]
    fn deep_nesting_stops_indenting() {
        let list: String = (0..30)
            .map(|i| format!("{}- level {i}\n", "  ".repeat(i)))
            .collect();
        let quote: String = (1..30)
            .map(|i| format!("{} q{i}\n\n", ">".repeat(i)))
            .collect();
        let gutter = list_gutter(16.0, 0.0);
        for (md, step) in [(list, gutter), (quote, 16.0 * 1.1)] {
            let (_, shapes) = render_shapes(md, None, 1 << 22, 900.0);
            let xs: Vec<f32> = (shapes.iter())
                .filter_map(|(_, s)| match s {
                    egui::Shape::Text(t) if t.galley.text().contains(char::is_alphabetic) => {
                        Some(t.pos.x)
                    }
                    _ => None,
                })
                .collect();
            let (lo, hi) = xs
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
            assert!(
                hi - lo <= step * 6.5,
                "indented {} past six levels of {step}",
                hi - lo
            );
            let bars = (shapes.iter())
                .filter(|(_, s)| matches!(s, egui::Shape::Rect(r) if r.rect.width() <= 3.5 && r.rect.height() > 10.0))
                .count();
            assert!(bars <= 6 * 29, "{bars} quote bars");
        }
    }

    /// Drive test R5: an all-empty row is one line tall, not two paddings.
    #[test]
    fn an_empty_table_row_is_a_line_tall() {
        let md = "| A | B |\n|---|---|\n|  |  |\n| 1 | 2 |\n";
        let (_, shapes) = render_shapes(md.into(), None, 1 << 22, 900.0);
        let ys: Vec<f32> = rules(&shapes).iter().map(|r| r.0).collect();
        let s = crate::settings::Settings::default();
        let line = s.base_size * s.typography.body_line_height;
        assert!(ys.len() >= 2, "{ys:?}");
        assert!(
            ys[1] - ys[0] >= line,
            "the empty row is {} tall",
            ys[1] - ys[0]
        );
    }

    /// Drive test R8: each wrapped line of a centred cell is centred, not
    /// only the block of lines.
    #[test]
    fn wrapped_lines_in_a_centred_cell_are_each_centred() {
        let md = "| a | Middle |\n|---|:-:|\n| x | one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen end |\n";
        let (_, shapes) = render_shapes(md.into(), None, 1 << 22, 420.0);
        let t = (text_shapes(&shapes).into_iter())
            .find(|t| t.galley.rows.len() > 2)
            .expect("no wrapped cell");
        let mid = |r: &egui::epaint::text::PlacedRow| {
            let ink = r.row.glyphs.iter().filter(|g| !g.chr.is_whitespace());
            let (a, b) = ink.fold((f32::MAX, f32::MIN), |(a, b), g| {
                (a.min(g.pos.x), b.max(g.max_x()))
            });
            r.pos.x + (a + b) / 2.0
        };
        let first = mid(&t.galley.rows[0]);
        for r in &t.galley.rows {
            assert!((mid(r) - first).abs() < 1.5, "{} against {first}", mid(r));
        }
    }

    /// Drive test R11 (c), (d), (f): the first column's text lines up with
    /// the body text; rules are whole pixels (2 under the header, 1 between
    /// rows); the last row has a rule under it unless a thematic break
    /// follows (review 08 P3).
    #[test]
    fn a_table_lines_up_with_the_text_and_closes_with_a_rule() {
        let md = "Body text\n\n| Query | Old |\n|---|---|\n| one | 38 ms |\n| two | 52 ms |\n";
        let (_, shapes) = render_shapes(md.into(), None, 1 << 22, 900.0);
        let texts = text_shapes(&shapes);
        let left = |want: &str| {
            let t = texts.iter().find(|t| t.galley.text() == want).unwrap();
            t.pos.x + t.galley.rows[0].row.glyphs[0].pos.x
        };
        assert!(
            (left("Query") - left("Body text")).abs() < 1.0,
            "Query at {} under body text at {}",
            left("Query"),
            left("Body text")
        );
        let rs = rules(&shapes);
        assert_eq!(rs.len(), 3, "header, between rows, under the last: {rs:?}");
        assert_eq!(rs[0].2.width, 2.0, "{rs:?}");
        assert_eq!(rs[0].0.fract(), 0.0, "a 2 px rule on a pixel edge: {rs:?}");
        for r in &rs[1..] {
            assert_eq!(r.2.width, 1.0, "{rs:?}");
            assert_eq!(r.0.fract(), 0.5, "a 1 px rule on a pixel centre: {rs:?}");
        }
        let (_, shapes) = render_shapes(format!("{md}\n---\n"), None, 1 << 22, 900.0);
        assert_eq!(
            rules(&shapes).len(),
            3,
            "a thematic break closes it instead"
        );
    }

    /// Drive test R11 (e): table rules hold 3:1 in High contrast, and Dark's
    /// body rules are stronger than 1.79:1.
    #[test]
    fn table_rules_are_visible() {
        use crate::theme::{ThemeKind, contrast};
        for k in ThemeKind::ALL {
            let p = k.palette();
            let (head, body) = table_rules(&p);
            assert!(contrast(head, p.page.0) >= 3.0, "{k:?} header");
            if k == ThemeKind::HighContrast {
                assert!(contrast(body, p.page.0) >= 3.0, "{k:?} body");
            }
            if k == ThemeKind::Dark {
                assert!(contrast(body, p.page.0) >= 2.5, "{k:?} body");
            }
        }
    }

    /// Drive test R11 (g): a column that wraps into less than its width
    /// gives the rest to a column that still wraps.
    #[test]
    fn wrapped_columns_give_their_slack_back() {
        let mut w = vec![200.0, 80.0];
        give_back(&mut w, &[260.0, 120.0], &[130.0, 80.0]);
        assert_eq!(w[1], 120.0, "the wrapping column gets what it wants: {w:?}");
        assert!((w.iter().sum::<f32>() - 280.0).abs() < 0.01, "{w:?}");
        assert!(w[0] >= 130.0, "{w:?}");
    }

    #[test]
    fn code_copy_control_never_covers_code() {
        let md = format!(
            "```
{}
short
```
",
            "word ".repeat(60)
        );
        for width in [900.0, 500.0] {
            let (_, texts) = render_full(md.clone(), None, 1 << 22, width);
            let bad = overlaps(&texts);
            assert!(bad.is_empty(), "{width}: overlapping {bad:?}");
        }
    }

    #[test]
    fn list_gutter_fits_wide_numbers() {
        assert_eq!(list_gutter(16.0, 10.0), 16.0 * 1.7);
        // "100." at 30 points needs 30 + 0.45B to its right and 0.15B to its left.
        assert_eq!(list_gutter(16.0, 30.0), 30.0 + 16.0 * 0.6);
    }

    #[test]
    fn wide_tables_never_overlap_text() {
        for width in [900.0, 600.0, 400.0] {
            let (_, texts) = render_full(WIDE_TABLE.to_owned(), None, 1 << 22, width);
            assert!(texts.len() >= 21, "{width}: {} texts", texts.len());
            let bad = overlaps(&texts);
            assert!(bad.is_empty(), "{width}: overlapping {bad:?}");
        }
    }

    /// A document whose first image is on screen and whose other ten sit far
    /// below the viewport, the first `side` pixels wide.
    fn image_doc(side: u32) -> (tempfile::TempDir, PathBuf, String) {
        let dir = tempfile::tempdir().unwrap();
        let mut md = String::from("![top](img0.png)\n\n");
        md.push_str(&"Filler paragraph.\n\n".repeat(300));
        for i in 0..11 {
            let s = if i == 0 { side } else { 64 };
            image::RgbaImage::new(s, s / 2)
                .save(dir.path().join(format!("img{i}.png")))
                .unwrap();
            if i > 0 {
                md.push_str(&format!("![below {i}](img{i}.png)\n\n"));
            }
        }
        let path = dir.path().join("doc.md");
        (dir, path, md)
    }

    #[test]
    fn only_visible_images_are_decoded() {
        let (_dir, path, md) = image_doc(64);
        let uploads = render_at(md, Some(path), 1 << 22);
        assert_eq!(uploads.len(), 1, "uploaded {uploads:?}");
    }

    #[test]
    fn images_are_downscaled_to_their_display_size() {
        let (_dir, path, md) = image_doc(3000);
        let uploads = render_at(md, Some(path), 1 << 22);
        // The column is at most 900 points wide at 1 pixel per point.
        assert!(
            uploads.iter().all(|[w, _]| *w <= 900),
            "uploaded {uploads:?}"
        );
    }

    #[test]
    fn deep_nesting_renders_on_a_normal_stack() {
        // 1 MB is the Windows main-thread stack.
        render(format!("{} x\n", ">".repeat(5000)), 1 << 20);
        render(format!("{}x\n", "- ".repeat(5000)), 1 << 20);
    }

    #[test]
    fn cache_parses_once_per_text() {
        let mut c = Cache::default();
        assert!(c.sync("# a", 1));
        assert!(!c.sync("# a", 1), "same text must not re-parse");
        c.heights[0] = Some(10.0);
        assert!(!c.sync("# a", 2));
        assert_eq!(c.heights, vec![None], "a new layout forgets heights");
        assert!(c.sync("# b\n\nc", 2));
        assert_eq!(c.blocks.len(), 2);
        assert_eq!(c.heights.len(), 2);
    }

    #[test]
    fn layout_key_covers_theme_scale_and_folder() {
        let s = crate::settings::Settings::default();
        const L: crate::theme::Palette = crate::theme::LIGHT;
        let k = layout_key(700.0, &s, &L, 1.0, None);
        assert_eq!(k, layout_key(700.0, &s, &L, 1.0, None));
        assert_ne!(
            k,
            layout_key(700.0, &s, &crate::theme::DRACULA, 1.0, None),
            "theme"
        );
        assert_ne!(k, layout_key(700.0, &s, &L, 1.5, None), "scale");
        assert_ne!(
            k,
            layout_key(700.0, &s, &L, 1.0, Some(Path::new("x"))),
            "folder"
        );
        assert_ne!(k, layout_key(701.0, &s, &L, 1.0, None), "width");
    }

    #[test]
    fn only_web_links_open() {
        assert!(is_web("https://spec.commonmark.org/"));
        assert!(is_web("MAILTO:a@b.c"));
        assert!(!is_web("notes/other.md"));
        assert!(!is_web("file:///c/x"));
    }

    #[test]
    fn remote_images_never_reach_the_loader() {
        // The renderer only loads what `resolve_image` returns; a URL resolves to nothing.
        assert!(model::resolve_image("https://example.com/a.png", Some(Path::new("."))).is_none());
    }
}
