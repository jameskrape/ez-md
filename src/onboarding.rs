//! First-run setup (R-N1, R-N1a, R-N1b): on a first start the app offers two
//! ways to set it up (talk to your coding agent, or pick in the app from live
//! examples of your own page) and a quiet way to skip.

use crate::doc::{Document, Mode};
use crate::fonts::{self, Found};
use crate::settings::{BarPosition, ReadingFace, Settings};
use crate::settings_ui::{lift, unfold_for};
use crate::style;
use crate::theme::{self, Palette};
use crate::toast::Toast;
use crate::views::{self, Env};
use eframe::egui::{
    self, Align2, Area, FontFamily, FontId, Frame, Id, Key, Margin, Modifiers, Order, Rect,
    Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};
use eframe::egui::{Color32, Galley};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

/// Which part of setup is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    First,
    Agent,
    Page,
}

/// What the app does after a frame of setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    Stay,
    Close,
    AllSettings,
}

/// One choice on the in-app page.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Theme(String),
    Size(f32),
    /// Serif or Sans: sets `reading_face` and clears `body_font` (R-Q4b).
    Face(ReadingFace),
    Mode(Mode),
    Bar(BarPosition),
}

/// The screen setup opens on, if any: on a first start (no settings file)
/// with `onboarding` on, never in background or capture runs unless a capture
/// asks for it with `EZ_MD_CAPTURE_UI=onboarding[:agent|:page]`.
pub fn should_show(
    had_file: bool,
    s: &Settings,
    background: bool,
    capture_ui: Option<&str>,
) -> Option<Screen> {
    if let Some(step) = capture_ui.and_then(|c| c.strip_prefix("onboarding")) {
        return match step {
            ":agent" => Some(Screen::Agent),
            ":page" => Some(Screen::Page),
            _ => Some(Screen::First),
        };
    }
    (!had_file && s.onboarding && !background).then_some(Screen::First)
}

/// Applies a pick to the settings.
pub fn apply(p: &Pick, s: &mut Settings) {
    match p {
        Pick::Theme(t) => s.theme = t.clone(),
        Pick::Size(v) => s.base_size = *v,
        Pick::Face(f) => {
            s.reading_face = *f;
            s.body_font = None;
        }
        Pick::Mode(m) => s.default_mode = *m,
        Pick::Bar(b) => s.bar_position = *b,
    }
}

/// Whether a pick is the settings' current value.
pub fn chosen(p: &Pick, s: &Settings) -> bool {
    match p {
        Pick::Theme(t) => s.theme.eq_ignore_ascii_case(t),
        Pick::Size(v) => s.base_size == *v,
        Pick::Face(f) => s.reading_face == *f && s.body_font.is_none(),
        Pick::Mode(m) => s.default_mode == *m,
        Pick::Bar(b) => s.bar_position == *b,
    }
}

/// The faces the Serif and Sans tiles draw in: each face's automatic pick
/// (`fonts::reading`), or none when either is missing.
pub fn font_options(body: &[Found], sans: &[Found]) -> Vec<String> {
    let pick = |f| fonts::reading(body, sans, f, None).map(|f| f.name.clone());
    match (pick(ReadingFace::Serif), pick(ReadingFace::Sans)) {
        (Some(a), Some(b)) if a != b => vec![a, b],
        _ => Vec::new(),
    }
}

/// What setup draws with, from the app.
pub struct Inputs<'a> {
    pub pal: &'a Palette,
    /// The active tab: its opening is what the examples show.
    pub doc: Option<&'a Document>,
    pub dir: Option<&'a Path>,
    /// `font_options`, installed as `fonts::specimen(i)`.
    pub fonts: &'a [String],
    /// The theme library, for the theme row.
    pub themes: &'a [(String, Palette)],
    pub toast: &'a mut Toast,
}

/// The open setup.
pub struct Setup {
    pub screen: Screen,
    /// Opened from the popup: Skip reads "Close".
    pub reopened: bool,
    /// Put the keyboard on the first choice next frame.
    focus_first: bool,
    opened: Option<f64>,
    copied: Option<f64>,
    /// One Read copy per example, kept while what it shows is unchanged, so
    /// the examples draw from warm caches (R-N1b: frame time).
    previews: HashMap<(usize, usize), (u64, Document)>,
}

const CARD_W: f32 = 420.0;
const TILE: egui::Vec2 = vec2(280.0, 160.0);
const GAP: f32 = 16.0;
/// The opening the examples show: enough for a first screen.
const OPENING: usize = 1600;
/// Shown when no document is open.
const SAMPLE: &str = "# Notes for the week\n\n\
A page in ez-md reads like this. Pick what suits you; each choice applies at once.\n\n\
## Monday\n\n\
- Draft the **plan** and share it\n\
- Read the notes from *last week*\n\n\
> Quiet chrome, the page first.\n\n\
Text wraps to a comfortable line, and `code` sits in its own face.\n";

impl Setup {
    pub fn open(screen: Screen, reopened: bool) -> Setup {
        Setup {
            screen,
            reopened,
            focus_first: true,
            opened: None,
            copied: None,
            previews: HashMap::new(),
        }
    }

    /// "Talk to your AI to set up": copies the prompt, shows the agent screen.
    pub fn talk(&mut self, ctx: &egui::Context, dir: Option<&Path>) {
        let dir = dir.unwrap_or(Path::new("the ez-md settings folder"));
        ctx.copy_text(crate::settings_more::agent_prompt(dir));
        self.copied = Some(ctx.input(|i| i.time));
        self.screen = Screen::Agent;
        self.focus_first = true;
    }

    /// "Skip setup" (or "Close"): writes nothing.
    pub fn skip(&mut self) -> Out {
        Out::Close
    }

    /// Setup's keys, before any shortcut: Escape goes back a level (out from
    /// the first screen), Left and Right move between choices.
    pub fn keys(&mut self, ctx: &egui::Context) -> Out {
        let (esc, left, right) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(Modifiers::NONE, Key::ArrowRight),
            )
        });
        if left || right {
            let dir = match left {
                true => egui::FocusDirection::Previous,
                false => egui::FocusDirection::Next,
            };
            ctx.memory_mut(|m| m.move_focus(dir));
        }
        if !esc {
            return Out::Stay;
        }
        match self.screen {
            Screen::First => self.skip(),
            Screen::Agent | Screen::Page => {
                self.screen = Screen::First;
                self.focus_first = true;
                Out::Stay
            }
        }
    }

    /// Draws setup in the document area `ui`: the page replaces the document,
    /// the first and agent screens are a card over it.
    pub fn show(&mut self, ui: &mut Ui, s: &mut Settings, inp: Inputs) -> Out {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let opened = *self.opened.get_or_insert(now);
        let k = unfold_for(
            now - opened,
            s.timing.popup_unfold_seconds,
            s.animations.motion(),
        );
        if k < 1.0 {
            ctx.request_repaint();
        }
        if self.screen == Screen::Page {
            ui.multiply_opacity(k);
            return self.page(ui, s, inp);
        }
        let area = ui.max_rect();
        let pal = inp.pal;
        let mut out = Out::Stay;
        // Modal (drive R3-2): nothing behind the card takes keys or focus.
        let id = Id::unique("ez-md-setup-card");
        let card = Area::new(id)
            .kind(egui::UiKind::Modal)
            .sense(egui::Sense::hover())
            .interactable(true)
            .order(Order::Foreground)
            .pivot(Align2::CENTER_CENTER)
            .fixed_pos(area.center())
            .fade_in(false);
        let resp = egui::Modal::new(id)
            .area(card)
            .frame(egui::Frame::NONE)
            .backdrop_color(style::MODAL_BACKDROP)
            .show(&ctx, |ui| {
                ui.multiply_opacity(k);
                card_frame(ui.style()).show(ui, |ui| {
                    ui.set_width(CARD_W - 2.0 * style::PAD_DIALOG);
                    ui.spacing_mut().item_spacing.y = style::S2;
                    out = match self.screen {
                        Screen::Agent => self.agent(ui, pal, inp.dir),
                        _ => self.first(ui, s, pal, inp.dir),
                    };
                });
            });
        if out == Out::Stay && resp.response.clicked_elsewhere() {
            out = self.skip();
        }
        out
    }

    fn first(&mut self, ui: &mut Ui, s: &Settings, pal: &Palette, dir: Option<&Path>) -> Out {
        title(ui, pal, "Set up ez-md");
        line(
            ui,
            pal,
            "Choose how to set it up. You can change everything later in settings.",
        );
        ui.add_space(style::S2);
        let talk = choice(
            ui,
            pal,
            "Talk to your AI to set up",
            None,
            "Copies a prompt for your coding agent. It asks what you like and sets it up.",
            true,
        );
        if std::mem::take(&mut self.focus_first) {
            talk.request_focus();
        }
        if talk.clicked() {
            self.talk(ui.ctx(), dir);
        }
        let page = choice(
            ui,
            pal,
            "Set up in the app",
            None,
            "Scroll through live examples and click the ones you like.",
            true,
        );
        if page.clicked() {
            self.screen = Screen::Page;
            self.opened = None;
        }
        let skip = match self.reopened {
            true => choice(ui, pal, "Close", None, "", false),
            false => choice(
                ui,
                pal,
                "Skip setup",
                Some("Not recommended"),
                "Keeps the defaults.",
                false,
            ),
        };
        if skip.clicked() {
            return self.skip();
        }
        // The corner is the one control nothing else introduces; name both
        // parts once, quietly (docs/research/minimal-chrome.md).
        if !self.reopened {
            ui.add_space(4.0);
            let y = ui.cursor().top();
            ui.painter().hline(
                ui.max_rect().x_range(),
                y,
                Stroke::new(1.0, lift(pal.bar.0, pal, 0.10)),
            );
            ui.add_space(8.0);
            let edge = match s.bar_position {
                BarPosition::Bottom => "bottom",
                BarPosition::Top => "top",
            };
            ui.label(
                RichText::new(format!(
                    "Later, use the corner at the {edge} right. The tab with the \
                     mode's name lists Source, Live and Read; the dots beside it \
                     open settings."
                ))
                .size(12.0)
                .color(pal.muted.0),
            );
        }
        Out::Stay
    }

    fn agent(&mut self, ui: &mut Ui, pal: &Palette, dir: Option<&Path>) -> Out {
        title(ui, pal, "Prompt copied");
        line(
            ui,
            pal,
            "Paste it into your coding agent. It asks a few questions, and ez-md \
             changes as it writes your settings.",
        );
        let prompt = crate::settings_more::agent_prompt(
            dir.unwrap_or(Path::new("the ez-md settings folder")),
        );
        Frame::new()
            .fill(pal.code_bg.0)
            .corner_radius(style::control(ui.visuals()))
            .inner_margin(Margin::same(style::S3 as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(
                    egui::Label::new(
                        RichText::new(prompt)
                            .family(fonts::family(fonts::MONO))
                            .size(12.5)
                            .color(pal.ink.0),
                    )
                    .selectable(true),
                );
            });
        ui.add_space(style::S2);
        let now = ui.input(|i| i.time);
        let copied = self.copied.is_some_and(|t| now - t < 1.6);
        if copied {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(300));
        }
        let mut out = Out::Stay;
        ui.horizontal(|ui| {
            let again = button(ui, if copied { "Copied" } else { "Copy again" }, false);
            if std::mem::take(&mut self.focus_first) {
                again.request_focus();
            }
            if again.clicked() {
                self.talk(ui.ctx(), dir);
            }
            if button(ui, "Done", true).clicked() {
                out = Out::Close;
            }
            if button(ui, "Back", false).clicked() {
                self.screen = Screen::First;
                self.focus_first = true;
            }
        });
        out
    }

    /// The one scrolling page of rows (R-N1b).
    fn page(&mut self, ui: &mut Ui, s: &mut Settings, inp: Inputs) -> Out {
        let pal = inp.pal;
        let (text, name) = match inp.doc {
            Some(d) if !d.text.trim().is_empty() => (opening(&d.text), d.title()),
            _ => (SAMPLE, "Notes.md".to_owned()),
        };
        let mut out = Out::Stay;
        let mut picked = None;
        let focus_first = std::mem::take(&mut self.focus_first);
        ScrollArea::vertical()
            .id_salt("ez-md-setup-page")
            .auto_shrink(false)
            .show(ui, |ui| {
                let avail = ui.available_width();
                let width = (3.0 * TILE.x + 2.0 * GAP).min(avail - 48.0).max(TILE.x);
                ui.horizontal(|ui| {
                    ui.add_space(((avail - width) / 2.0).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        ui.add_space(32.0);
                        title(ui, pal, "Set up in the app");
                        line(ui, pal, "Click an example to use it. It applies at once.");
                        for (r, row) in rows().into_iter().enumerate() {
                            ui.add_space(style::S4);
                            ui.label(
                                RichText::new(row.title)
                                    .size(14.0)
                                    .strong()
                                    .color(pal.ink.0),
                            );
                            ui.add_space(style::S2);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                                for (o, opt) in row.opts.iter().enumerate() {
                                    let resp = self.tile(
                                        ui,
                                        s,
                                        &Source {
                                            pal,
                                            themes: inp.themes,
                                            text,
                                            name: &name,
                                            fonts: inp.fonts.len() == 2,
                                        },
                                        (r, o),
                                        opt,
                                        &mut *inp.toast,
                                    );
                                    if focus_first && r == 0 && o == 0 {
                                        resp.request_focus();
                                    }
                                    if resp.clicked() {
                                        picked = Some(opt.pick.clone());
                                    }
                                }
                            });
                        }
                        ui.add_space(style::S6);
                        line(ui, pal, "Every other setting is in All settings.");
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if button(ui, "All settings", false).clicked() {
                                out = Out::AllSettings;
                            }
                            if button(ui, "Done", true).clicked() {
                                out = Out::Close;
                            }
                        });
                        ui.add_space(40.0);
                    });
                });
            });
        if let Some(p) = picked {
            apply(&p, s);
        }
        out
    }

    /// One example: the first screen as it would look with the option, true
    /// size and cropped, with its name under it. Drawn only when on screen.
    fn tile(
        &mut self,
        ui: &mut Ui,
        s: &Settings,
        src: &Source,
        slot: (usize, usize),
        opt: &Opt,
        toast: &mut Toast,
    ) -> Response {
        let (rect, resp) = ui.allocate_exact_size(TILE + vec2(0.0, 24.0), Sense::click());
        let name = opt.name.clone();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let pal = src.pal;
        let shot = Rect::from_min_size(rect.min, TILE);
        let mut ts = s.clone();
        apply(&opt.pick, &mut ts);
        let tile_pal = match &opt.pick {
            Pick::Theme(t) => (src.themes.iter())
                .find(|(n, _)| n.eq_ignore_ascii_case(t))
                .map_or(*pal, |(_, p)| *p),
            _ => *pal,
        };
        match &opt.pick {
            Pick::Face(_) => {
                let family = match src.fonts {
                    true => fonts::specimen(opt.index),
                    false => FontFamily::Proportional,
                };
                specimen(ui, shot, &tile_pal, family, ts.base_size, src.text);
            }
            _ => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (src.text, &ts.theme, ts.base_size.to_bits(), &ts.body_font).hash(&mut h);
                format!("{:?}{:?}", ts.default_mode, ts.bar_position).hash(&mut h);
                let key = h.finish();
                let entry = self
                    .previews
                    .entry(slot)
                    .or_insert_with(|| (0, Document::new_untitled(Mode::Read)));
                if entry.0 != key {
                    let mut d = Document::new_untitled(ts.default_mode);
                    d.text = src.text.to_owned();
                    *entry = (key, d);
                }
                let bar = matches!(opt.pick, Pick::Bar(_)).then_some(ts.bar_position);
                preview(ui, shot, &ts, &tile_pal, &mut entry.1, src.name, bar, toast);
            }
        }
        let cr = style::control(ui.visuals());
        let p = ui.painter();
        // The page runs on past the card: fade it out rather than slice a
        // heading through its letters (drive S15). The bar cards end in the bar.
        if !matches!(opt.pick, Pick::Bar(_)) {
            crate::settings_ui::fade(&p.with_clip_rect(shot), shot, tile_pal.page.0, false);
        }
        // Following the system, the theme it shows is the one in use (NEW-4).
        let selected = chosen(&opt.pick, s)
            || (matches!(opt.pick, Pick::Theme(_))
                && crate::config::runtime::is_system(&s.theme)
                && tile_pal == *pal);
        let mark = match theme::contrast(pal.accent.0, pal.page.0) >= 3.0 {
            true => pal.accent.0,
            false => pal.ink.0,
        };
        let edge = match (selected, resp.hovered()) {
            (true, _) => Stroke::new(2.0, mark),
            (false, true) => Stroke::new(1.0, pal.muted.0),
            (false, false) => Stroke::new(1.0, lift(pal.page.0, pal, 0.14)),
        };
        p.rect_stroke(shot, cr, edge, StrokeKind::Outside);
        if resp.has_focus() {
            p.rect_stroke(
                shot.expand(4.0),
                cr.saturating_add(2),
                style::focus_stroke(pal),
                StrokeKind::Outside,
            );
        }
        let caption = pos2(shot.left(), shot.bottom() + 12.0);
        let color = if selected { pal.ink.0 } else { pal.muted.0 };
        let g = p.layout_no_wrap(opt.name.clone(), FontId::proportional(13.0), color);
        let w = g.size().x;
        p.galley(pos2(caption.x, caption.y - g.size().y / 2.0), g, color);
        if opt.default {
            p.text(
                pos2(caption.x + w + 8.0, caption.y),
                Align2::LEFT_CENTER,
                "default",
                FontId::proportional(12.0),
                pal.muted.0,
            );
        }
        resp
    }
}

/// What every example shows.
struct Source<'a> {
    pal: &'a Palette,
    themes: &'a [(String, Palette)],
    text: &'a str,
    name: &'a str,
    /// The Serif and Sans specimens are installed (`font_options`).
    fonts: bool,
}

/// An option in a row.
struct Opt {
    name: String,
    pick: Pick,
    default: bool,
    /// For fonts: which `fonts::specimen` family draws it.
    index: usize,
}

struct Row {
    title: &'static str,
    opts: Vec<Opt>,
}

fn rows() -> Vec<Row> {
    let d = Settings::default();
    let opt = |name: &str, pick: Pick| Opt {
        name: name.to_owned(),
        default: chosen(&pick, &d),
        pick,
        index: 0,
    };
    let fonts = [ReadingFace::Serif, ReadingFace::Sans]
        .into_iter()
        .zip(["Serif", "Sans"])
        .enumerate()
        .map(|(i, (f, n))| Opt {
            index: i,
            ..opt(n, Pick::Face(f))
        })
        .collect();
    let mut rows = vec![
        Row {
            title: "Theme",
            // The built-ins, never System (R-Q4d, R-N1a).
            opts: crate::theme::ThemeKind::ALL
                .map(|k| opt(k.label(), Pick::Theme(k.label().to_owned())))
                .into(),
        },
        Row {
            title: "Text size",
            opts: vec![
                opt("Small", Pick::Size(16.0)),
                opt("Medium", Pick::Size(18.0)),
                opt("Large", Pick::Size(20.0)),
            ],
        },
        Row {
            title: "Reading font",
            opts: fonts,
        },
        Row {
            title: "New tabs open in",
            opts: [Mode::Read, Mode::Live, Mode::Source]
                .map(|m| opt(m.label(), Pick::Mode(m)))
                .into(),
        },
        Row {
            title: "Bar position",
            opts: vec![
                opt("Bottom", Pick::Bar(BarPosition::Bottom)),
                opt("Top", Pick::Bar(BarPosition::Top)),
            ],
        },
    ];
    // A choice of one is no choice.
    rows.retain(|r| r.opts.len() > 1);
    rows
}

/// The start of `text`, cut at a line end.
fn opening(text: &str) -> &str {
    if text.len() <= OPENING {
        return text;
    }
    let mut end = OPENING;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let cut = &text[..end];
    cut.rfind('\n').map_or(cut, |i| &cut[..=i])
}

/// The first screen as the app draws it, in `rect`: the document in its mode
/// with the tile's settings, and the bar when the row is about the bar. It
/// never takes input; the tile does.
#[allow(clippy::too_many_arguments)]
fn preview(
    ui: &mut Ui,
    rect: Rect,
    s: &Settings,
    pal: &Palette,
    doc: &mut Document,
    name: &str,
    bar: Option<BarPosition>,
    toast: &mut Toast,
) {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            // Not the row's centered layout: the page starts at the top.
            .layout(egui::Layout::top_down(egui::Align::Min))
            .id_salt(("setup-preview", doc.id)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.style_mut().visuals = theme::visuals(pal, &s.layout);
    child.style_mut().visuals.disabled_alpha = 1.0;
    // A picture of a page: no scroll bar on hover (drive S15).
    let bars = &mut child.style_mut().spacing.scroll;
    bars.dormant_handle_opacity = 0.0;
    bars.active_handle_opacity = 0.0;
    bars.interact_handle_opacity = 0.0;
    bars.dormant_background_opacity = 0.0;
    bars.active_background_opacity = 0.0;
    bars.interact_background_opacity = 0.0;
    child.disable();
    let p = child.painter().clone();
    p.rect_filled(rect, 0.0, pal.page.0);
    let h = s.bar.height;
    let strip = bar.map(|at| match at {
        BarPosition::Top => Rect::from_min_size(rect.min, vec2(rect.width(), h)),
        BarPosition::Bottom => Rect::from_min_max(pos2(rect.left(), rect.bottom() - h), rect.max),
    });
    // The view runs on past the crop, so its scroll fade falls outside it.
    let mut body = rect;
    body.max.y += 80.0;
    if bar == Some(BarPosition::Top)
        && let Some(st) = strip
    {
        body.min.y = st.bottom();
    }
    let mut inner = child.new_child(UiBuilder::new().max_rect(body));
    let mut env = Env {
        pal,
        settings: s,
        toast,
        find_highlight: None,
        find_scroll: false,
    };
    views::show(&mut inner, doc, &mut env);
    // The bar after the page, so the page never covers it.
    if let (Some(at), Some(strip)) = (bar, strip) {
        p.rect_filled(strip, 0.0, pal.bar.0);
        let label = p.layout_no_wrap(
            name.to_owned(),
            FontId::proportional(s.bar.text_size),
            pal.ink.0,
        );
        let tab_w = label.size().x + 24.0;
        p.galley(
            pos2(strip.left() + 12.0, strip.center().y - label.size().y / 2.0),
            label,
            pal.ink.0,
        );
        // The active tab's accent edge faces the page, as in the bar.
        let y = match at {
            BarPosition::Top => strip.bottom() - 1.0,
            BarPosition::Bottom => strip.top() + 1.0,
        };
        p.line_segment(
            [pos2(strip.left(), y), pos2(strip.left() + tab_w, y)],
            Stroke::new(2.0, pal.accent.0),
        );
    }
}

/// A reading face shown on the page: the opening's first heading and a
/// paragraph, in `family`.
fn specimen(ui: &Ui, rect: Rect, pal: &Palette, family: FontFamily, size: f32, text: &str) {
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    p.rect_filled(rect, 0.0, pal.page.0);
    // Until the face is installed (next frame), draw nothing in it.
    if !ui.fonts(|f| f.definitions().families.contains_key(&family)) {
        return;
    }
    let plain = |l: &str| {
        l.trim_start_matches(['#', '>', '-', '*', ' '])
            .replace(['*', '`', '_'], "")
    };
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let head = lines.next().map(plain).unwrap_or_default();
    let body = lines
        .find(|l| !l.starts_with('#'))
        .map(plain)
        .unwrap_or_default();
    // The theme and size tiles' 20 px inset, and one baseline for both faces.
    let (left, width) = (rect.left() + 20.0, rect.width() - 40.0);
    let baseline = |g: &egui::Galley, last: bool| {
        let row = if last { g.rows.last() } else { g.rows.first() };
        row.and_then(|r| r.glyphs.first().map(|c| r.pos.y + c.pos.y))
            .unwrap_or(0.0)
    };
    let head_size = size * 1.5;
    let head = p.layout(
        head,
        FontId::new(head_size, family.clone()),
        pal.ink.0,
        width,
    );
    let head_y = rect.top() + 20.0 + 1.2 * head_size - baseline(&head, false);
    let next = head_y + baseline(&head, true) + size * 2.2;
    p.galley(pos2(left, head_y), head, pal.ink.0);
    let body = p.layout(body, FontId::new(size, family), pal.ink.0, width);
    let body_y = next - baseline(&body, false);
    p.galley(pos2(left, body_y), body, pal.ink.0);
}

fn title(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.label(RichText::new(text).size(18.0).strong().color(pal.ink.0));
}

fn line(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.label(RichText::new(text).size(13.0).color(pal.muted.0));
}

/// A full-width choice on the first screen: its name, a muted tag beside it,
/// and what it does under it. `strong` choices read in ink; Skip is quiet.
fn choice(
    ui: &mut Ui,
    pal: &Palette,
    name: &str,
    tag: Option<&str>,
    what: &str,
    strong: bool,
) -> Response {
    let color = if strong { pal.ink.0 } else { pal.muted.0 };
    let (g, help, help_top, h) =
        choice_text(ui, name, what, color, pal.muted.0, ui.available_width());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let cr = style::control(ui.visuals());
    let p = ui.painter();
    // The two ways in read as targets at rest; Skip only on hover (design review).
    let t = match (resp.hovered() || resp.has_focus(), strong) {
        (true, _) => 0.08,
        (false, true) => 0.04,
        (false, false) => 0.0,
    };
    if t > 0.0 {
        p.rect_filled(rect, cr, lift(pal.bar.0, pal, t));
    }
    if resp.has_focus() {
        p.rect_stroke(rect, cr, style::focus_stroke(pal), StrokeKind::Inside);
    }
    let x = rect.left() + 12.0;
    let y = if what.is_empty() {
        rect.center().y
    } else {
        rect.top() + style::S3 + g.size().y / 2.0
    };
    let w = g.size().x;
    p.galley(pos2(x, y - g.size().y / 2.0), g, color);
    if let Some(t) = tag {
        p.text(
            pos2(x + w + 10.0, y),
            Align2::LEFT_CENTER,
            t,
            FontId::proportional(12.0),
            pal.muted.0,
        );
    }
    if let Some(help) = help {
        p.galley(pos2(x, rect.top() + help_top), help, pal.muted.0);
    }
    resp
}

/// A choice box's title and help galleys at `width`, where the help starts
/// below the box's top, and the box height.
fn choice_text(
    ui: &Ui,
    name: &str,
    what: &str,
    color: Color32,
    muted: Color32,
    width: f32,
) -> (Arc<Galley>, Option<Arc<Galley>>, f32, f32) {
    let p = ui.painter();
    let g = p.layout_no_wrap(name.to_owned(), FontId::proportional(14.0), color);
    if what.is_empty() {
        return (g, None, 0.0, 32.0);
    }
    let help = p.layout(
        what.to_owned(),
        FontId::proportional(12.5),
        muted,
        width - 24.0,
    );
    // Sized from the text, so help that wraps never leaves its box (R-T2).
    let top = style::S3 + g.size().y;
    let h = top + help.size().y + style::S3;
    (g, Some(help), top, h)
}

/// The first and agent screens' card: the shared panel, text 16 px in.
fn card_frame(style: &egui::Style) -> Frame {
    style::panel_frame(style, style::Touch::None).inner_margin(style::PAD_DIALOG)
}

/// A small framed button; `primary` reads in ink on a lifted fill.
fn button(ui: &mut Ui, label: &str, primary: bool) -> Response {
    let b = style::button_look(ui, label, primary).min_size(vec2(72.0, 28.0));
    style::show_button(ui, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Action;
    use crate::config::runtime::Runtime;

    #[test]
    fn setup_shows_on_a_first_start_only() {
        let s = Settings::default();
        assert_eq!(should_show(false, &s, false, None), Some(Screen::First));
        assert_eq!(should_show(true, &s, false, None), None);
        let off = Settings {
            onboarding: false,
            ..Settings::default()
        };
        assert_eq!(should_show(false, &off, false, None), None);
        // Test and capture runs use throwaway config dirs: never, unless asked.
        assert_eq!(should_show(false, &s, true, None), None);
        assert_eq!(should_show(false, &s, true, Some("settings")), None);
        assert_eq!(
            should_show(true, &s, true, Some("onboarding")),
            Some(Screen::First)
        );
        assert_eq!(
            should_show(true, &s, true, Some("onboarding:agent")),
            Some(Screen::Agent)
        );
        assert_eq!(
            should_show(true, &s, true, Some("onboarding:page")),
            Some(Screen::Page)
        );
    }

    #[test]
    fn skip_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut rt, s) = Runtime::load_from(Some(tmp.path().to_path_buf()));
        let mut setup = Setup::open(Screen::First, false);
        assert_eq!(setup.skip(), Out::Close);
        assert_eq!(rt.save(&s).unwrap(), None);
        // The app's own save on a skipped start holds no choice, only its place.
        let written: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("settings.json")).unwrap(),
        )
        .unwrap();
        let keys: Vec<&String> = written.as_object().unwrap().keys().collect();
        assert!(
            keys.iter().all(|k| *k == "session" || *k == "window"),
            "{keys:?}"
        );
    }

    #[test]
    fn each_pick_applies_at_once_and_is_saved() {
        let picks = [
            Pick::Theme("Dracula".into()),
            Pick::Size(20.0),
            Pick::Face(ReadingFace::Sans),
            Pick::Mode(Mode::Live),
            Pick::Bar(BarPosition::Top),
        ];
        let tmp = tempfile::tempdir().unwrap();
        let (mut rt, mut s) = Runtime::load_from(Some(tmp.path().to_path_buf()));
        for p in &picks {
            assert!(!chosen(p, &s), "{p:?} before");
            apply(p, &mut s);
            assert!(chosen(p, &s), "{p:?} after");
        }
        rt.commit(&mut s);
        rt.save(&s).unwrap();
        let text = std::fs::read_to_string(tmp.path().join("settings.json")).unwrap();
        for want in ["Dracula", "20", "sans", "Live", "Top"] {
            assert!(text.contains(want), "{want} in {text}");
        }
        // Picking the default again marks it.
        apply(&Pick::Size(18.0), &mut s);
        assert!(chosen(&Pick::Size(18.0), &s) && !chosen(&Pick::Size(20.0), &s));
    }

    #[test]
    fn talk_copies_the_prompt_and_shows_the_agent_screen() {
        let ctx = egui::Context::default();
        let dir = Path::new("cfg");
        let mut setup = Setup::open(Screen::First, false);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            setup.talk(ui.ctx(), Some(dir));
        });
        out.textures_delta.clear();
        assert_eq!(setup.screen, Screen::Agent);
        let want = crate::settings_more::agent_prompt(dir);
        assert!(
            out.platform_output
                .commands
                .iter()
                .any(|c| *c == egui::OutputCommand::CopyText(want.clone())),
            "{:?}",
            out.platform_output.commands
        );
    }

    #[test]
    fn the_popup_reopens_setup() {
        assert!(crate::settings_ui::closes_popup(Action::RunSetup));
    }
}

#[cfg(test)]
mod page_tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn found(name: &str) -> Found {
        Found {
            name: name.to_owned(),
            files: [Some((name.into(), 0)), Some((name.into(), 0)), None, None],
        }
    }

    #[test]
    fn font_options_are_the_automatic_serif_and_sans_picks() {
        let body = [found("Georgia"), found("Constantia")];
        let sans = [found("Arial"), found("Verdana")];
        let want = [
            fonts::reading(&body, &sans, ReadingFace::Serif, None)
                .unwrap()
                .name
                .clone(),
            fonts::reading(&body, &sans, ReadingFace::Sans, None)
                .unwrap()
                .name
                .clone(),
        ];
        assert_eq!(font_options(&body, &sans), want);
        assert!(font_options(&body, &[]).is_empty(), "no sans, no specimens");
    }

    #[test]
    fn the_reading_font_row_is_serif_and_sans() {
        let r = rows();
        let row = r.iter().find(|r| r.title == "Reading font").unwrap();
        let names: Vec<&str> = row.opts.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["Serif", "Sans"]);
        assert!(row.opts[0].default && !row.opts[1].default);
        let mut s = Settings {
            body_font: Some("Georgia".into()),
            ..Settings::default()
        };
        assert!(
            !chosen(&row.opts[0].pick, &s),
            "a named font is neither tile"
        );
        apply(&row.opts[1].pick, &mut s);
        assert_eq!((s.reading_face, s.body_font), (ReadingFace::Sans, None));
    }

    #[test]
    fn escape_goes_back_a_level_then_closes() {
        let ctx = egui::Context::default();
        let mut setup = Setup::open(Screen::Page, false);
        let esc = || egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut out = Out::Stay;
        ctx.run_ui(esc(), |ui| out = setup.keys(ui.ctx()))
            .textures_delta
            .clear();
        assert_eq!((out, setup.screen), (Out::Stay, Screen::First));
        ctx.run_ui(esc(), |ui| out = setup.keys(ui.ctx()))
            .textures_delta
            .clear();
        assert_eq!(out, Out::Close);
    }

    /// R-T2, R-O1 rule 5: each choice box on the first screen holds its help
    /// text, with S3 to spare under it, at 980x720.
    #[test]
    fn each_choice_box_holds_its_help_text() {
        let ctx = egui::Context::default();
        let avail = fonts::Available::scan();
        fonts::install(
            &ctx,
            fonts::pick(&avail.body, None),
            fonts::pick(&avail.mono, None),
        );
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(980.0, 720.0))),
            ..Default::default()
        };
        let helps = [
            "Copies a prompt for your coding agent. It asks what you like and sets it up.",
            "Scroll through live examples and click the ones you like.",
            "Keeps the defaults.",
        ];
        for _ in 0..2 {
            ctx.run_ui(input(), |ui| {
                ui.set_width(CARD_W - 2.0 * style::PAD_DIALOG);
                for what in helps {
                    let (_, help, top, h) = choice_text(
                        ui,
                        "Name",
                        what,
                        Color32::BLACK,
                        Color32::GRAY,
                        CARD_W - 2.0 * style::PAD_DIALOG,
                    );
                    let bottom = top + help.unwrap().size().y;
                    assert!(
                        bottom <= h - style::S3,
                        "{what}: help ends at {bottom}, box is {h}"
                    );
                }
            })
            .textures_delta
            .clear();
        }
    }

    /// R-T2, R-O1 rule 5: the card's text sits 16 px from its edge.
    #[test]
    fn the_card_pads_its_text_16() {
        let f = card_frame(&egui::Style::default());
        assert_eq!(f.inner_margin, Margin::same(16));
    }

    /// Draws the setup page `warm` frames, then `timed` more; returns their
    /// times and the preview document ids after the warm frames and at the end.
    fn page_frames(warm: usize, timed: usize) -> (Vec<Duration>, Vec<u64>, Vec<u64>) {
        let ctx = egui::Context::default();
        let avail = fonts::Available::scan();
        fonts::install(
            &ctx,
            fonts::pick(&avail.body, None),
            fonts::pick(&avail.mono, None),
        );
        let mut s = Settings::default();
        let pal = theme::builtin(&s.theme);
        let mut toast = Toast::default();
        let mut doc = Document::new_untitled(Mode::Live);
        doc.text = SAMPLE.repeat(40);
        let mut setup = Setup::open(Screen::Page, false);
        let mut frame = |setup: &mut Setup| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(980.0, 720.0))),
                ..Default::default()
            };
            let t = Instant::now();
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let inp = Inputs {
                        pal: &pal,
                        doc: Some(&doc),
                        dir: None,
                        fonts: &[],
                        themes: &crate::config::themes::Library::default().themes,
                        toast: &mut toast,
                    };
                    setup.show(ui, &mut s, inp);
                });
            });
            out.textures_delta.clear();
            ctx.tessellate(out.shapes, out.pixels_per_point);
            t.elapsed()
        };
        let ids = |s: &Setup| {
            let mut v: Vec<u64> = s.previews.values().map(|(_, d)| d.id).collect();
            v.sort();
            v
        };
        for _ in 0..warm {
            frame(&mut setup);
        }
        let warm_ids = ids(&setup);
        let times = (0..timed).map(|_| frame(&mut setup)).collect();
        (times, warm_ids, ids(&setup))
    }

    /// Drive S15: an example cut at its bottom edge fades out there, so a
    /// heading is never sliced through the middle of its letters.
    #[test]
    fn examples_fade_out_at_their_bottom_edge() {
        let ctx = egui::Context::default();
        fonts::install(&ctx, None, None);
        let mut s = Settings::default();
        let pal = theme::builtin(&s.theme);
        let mut toast = Toast::default();
        let mut doc = Document::new_untitled(Mode::Live);
        doc.text = SAMPLE.to_owned();
        let mut setup = Setup::open(Screen::Page, false);
        let mut fades = 0;
        for _ in 0..4 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(980.0, 720.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let inp = Inputs {
                        pal: &pal,
                        doc: Some(&doc),
                        dir: None,
                        fonts: &[],
                        themes: &crate::config::themes::Library::default().themes,
                        toast: &mut toast,
                    };
                    setup.show(ui, &mut s, inp);
                });
            });
            out.textures_delta.clear();
            // A fade: four corners, clear on top, solid at the bottom.
            fades = (out.shapes.iter())
                .filter(|c| match &c.shape {
                    egui::Shape::Mesh(m) => {
                        let v = &m.vertices;
                        v.len() == 4
                            && v[0].pos.y == v[1].pos.y
                            && v[0].pos.y > v[2].pos.y
                            && v[2].color == egui::Color32::TRANSPARENT
                            && v[0].color != egui::Color32::TRANSPARENT
                    }
                    _ => false,
                })
                .count();
        }
        assert!(fades >= 3, "{fades} examples fade out");
    }

    /// R-N1b, the work a frame does: only the examples on screen are built,
    /// and warm frames reuse them (no example rebuilt, so the layout caches
    /// hold). Wall time is the release bench below; a debug gate on a loaded
    /// machine cannot time a frame.
    #[test]
    fn the_page_builds_only_visible_examples_and_reuses_them() {
        let (_, warm, end) = page_frames(5, 20);
        assert!(
            (3..12).contains(&warm.len()),
            "{} examples built",
            warm.len()
        );
        assert_eq!(warm, end, "an example was rebuilt on a warm frame");
    }

    /// R-N1b: a dozen live examples on screen stay within a 60 Hz frame once
    /// warm. Run with scripts/bench-live.sh (release).
    #[test]
    #[ignore = "benchmark; run scripts/bench-live.sh (release)"]
    fn bench_live_setup_page_within_a_frame() {
        let (mut times, _, _) = page_frames(5, 21);
        times.sort();
        let median = times[10];
        eprintln!(
            "  setup page frame median {:.2} ms",
            median.as_secs_f64() * 1e3
        );
        assert!(median < Duration::from_millis(16), "{median:?}");
    }
}
