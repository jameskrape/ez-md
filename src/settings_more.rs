//! The second page of the settings popup ("All settings", R-G5): every
//! setting from `config::meta`, grouped, with plain labels; the palette roles
//! as color buttons; the profile picker; and "Ask your agent", which copies a
//! prompt pointing a coding agent at `AGENT_GUIDE.md` in the config dir.
//!
//! The page edits the settings as JSON, one value per row, and turns them back
//! into `Settings` at the end of the frame, so a new setting needs only its
//! line in `config::meta` to appear here.

use crate::config::meta::{self, Kind};
use crate::config::runtime::{GUIDE_FILE, info};
use crate::settings::Settings;
use crate::settings_ui::{Ctx, focus_ring, row, row_highlight, section, segmented, toggle};
use eframe::egui::{
    self, Align2, ComboBox, DragValue, FontId, Id, RichText, Sense, Stroke, TextEdit, Ui, pos2,
    vec2,
};
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Page {
    #[default]
    Main,
    All,
}

impl Page {
    /// The page a popup opens on: "All settings" only for a capture run that
    /// asks for it (`EZ_MD_CAPTURE_UI=settings:all`).
    pub fn first() -> Page {
        let more = std::env::var_os("EZ_MD_CAPTURE").is_some()
            && std::env::var("EZ_MD_CAPTURE_UI")
                .is_ok_and(|v| v.trim_start_matches("focus:") == "settings:all");
        if more { Page::All } else { Page::Main }
    }
}

/// The prompt "Ask your agent" copies, naming the guide by its full path.
pub fn agent_prompt(dir: &Path) -> String {
    format!(
        "Read {} and follow it to interview me and configure ez-md for me.",
        dir.join(GUIDE_FILE).display()
    )
}

const TEXT: f32 = 13.0;
const ROW_H: f32 = 24.0;

/// A full-width row that leads somewhere: label, and a painted chevron that
/// points the way it goes.
fn nav_row(ui: &mut Ui, c: &mut Ctx, label: &str, back: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if std::mem::take(&mut c.first) {
        resp.request_focus();
    }
    row_highlight(ui, &resp, c, rect);
    let p = ui.painter();
    let y = rect.center().y;
    let (tx, cx) = if back {
        (rect.left() + 22.0, rect.left() + 11.0)
    } else {
        // The tip ends 8 px in, on the shortcuts' edge (review 6 A7).
        (rect.left() + 8.0, rect.right() - 10.0)
    };
    p.text(
        pos2(tx, y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(TEXT),
        c.pal.ink.0,
    );
    let d = if back { -1.0 } else { 1.0 };
    let s = Stroke::new(1.4, c.pal.muted.0);
    p.line_segment([pos2(cx - 2.0 * d, y - 4.0), pos2(cx + 2.0 * d, y)], s);
    p.line_segment([pos2(cx + 2.0 * d, y), pos2(cx - 2.0 * d, y + 4.0)], s);
    resp.clicked()
}

/// The profile picker, the first row under Appearance (R-Q4h): None, the built-in Wide spacing (R-Q4f), then the file's.
///
/// `all`: on All settings, where the field keeps the Reset column clear as
/// every row's does, and its caption slot is the break before the first
/// group (final review F3).
pub fn profile_row(ui: &mut Ui, c: &mut Ctx, s: &mut Settings, all: bool) {
    use crate::config::profiles::{WIDE, WIDE_ABOUT, names};
    row(ui, c, "Profile", |ui| {
        let current = s.profile.clone().unwrap_or_else(|| "None".to_owned());
        let width = if all {
            value_width(ui, |ui| {
                ui.add_visible(false, reset_button());
            })
        } else {
            VALUE_W
        };
        crate::settings_ui::combo_style(ui, c);
        let r = ComboBox::from_id_salt("profile")
            .icon(crate::settings_ui::chevron(c))
            .selected_text(RichText::new(current).size(TEXT))
            .width(width)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut s.profile, None, "None");
                for n in names(s) {
                    let r = ui.selectable_value(&mut s.profile, Some(n.clone()), &n);
                    if n == WIDE {
                        r.on_hover_text(WIDE_ABOUT);
                    }
                }
            })
            .response;
        focus_ring(ui, &r, c, r.rect);
    });
    // A caption line is as tall as its text, not a control row, so the
    // slot kept below costs one line (finish review).
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        // Wraps at the rows' right inset, clear of the scroll bar (M1).
        ui.set_max_width(ui.available_width() - 8.0);
        // R-H2: say where edits go while a profile is active.
        if let Some(p) = &s.profile {
            let about = if p == WIDE {
                WIDE_ABOUT.to_owned() + " "
            } else {
                String::new()
            };
            // One left edge for every wrapped line (R-O1 rule 5).
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                // Nothing is saved while settings.json is broken (G3, R-Q26).
                let saved = match info(ui.ctx()).broken {
                    true => String::new(),
                    false => format!("Changes here are saved to {p}."),
                };
                let line = format!("{about}{saved}");
                let line = if line.trim().is_empty() {
                    " "
                } else {
                    line.trim_end()
                };
                let text = RichText::new(line).size(12.0).color(c.pal.muted.0);
                ui.add(egui::Label::new(text).wrap());
            });
        } else {
            // With no profile the line says where changes go (R-Q26), so the
            // slot is never empty and choosing one moves no row (drive S11a);
            // blank while settings.json is broken, as nothing is saved then.
            let line = if info(ui.ctx()).broken {
                " "
            } else {
                NO_PROFILE
            };
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let text = RichText::new(line).size(12.0).color(c.pal.muted.0);
                ui.add(egui::Label::new(text).wrap());
            });
        }
    });
}

/// The Profile caption with no profile chosen: where changes go (R-Q26).
pub const NO_PROFILE: &str = "Changes here are saved to settings.json.";

/// While settings.json does not parse, a line in the error colour that
/// stays as long as the file is broken (drive S3, R-O1 rule 11).
pub(crate) fn broken_note(ui: &mut Ui, c: &Ctx) {
    if info(ui.ctx()).broken {
        ui.add_space(crate::style::S1);
        note(
            ui,
            RichText::new(crate::config::runtime::BROKEN)
                .size(12.0)
                .color(c.pal.danger.0),
        );
    }
}

/// The bottom of the main page: the way to "All settings", "Ask your agent"
/// and "Run setup again" (R-N1a). True when setup is asked for.
///
/// `compact`, for a short window, keeps only the two rows R-J5 pins, one
/// row each, so the settings above keep room (drive S8, S16); "Run setup
/// again" then ends the scrolling rows (`setup_row`).
pub fn footer(ui: &mut Ui, c: &mut Ctx, page: &mut Page, compact: bool) -> bool {
    // Rows touch, as in the popup above, so the footer fits short windows (R-J5).
    ui.spacing_mut().item_spacing.y = 0.0;
    if !compact {
        section(ui, c, "Advanced");
    }
    if nav_row(ui, c, "All settings", false) {
        *page = Page::All;
    }
    if compact {
        ask_agent(ui, c, false);
        return false;
    }
    // The question belongs to its answer, not to the row above (R-T2).
    ui.add_space(crate::style::S2);
    ask_agent(ui, c, true);
    let setup = setup_row(ui, c);
    ui.add_space(4.0);
    setup
}

/// "Run setup again" (R-N1a); true when clicked.
pub(crate) fn setup_row(ui: &mut Ui, c: &mut Ctx) -> bool {
    nav_row(ui, c, "Run setup again", false)
}

/// "Want the advanced configuration? Ask your agent." as one full-width row;
/// a click copies the prompt and the right side says "Copied" for a moment.
fn ask_agent(ui: &mut Ui, c: &mut Ctx, question: bool) {
    let dir = info(ui.ctx()).dir.clone();
    let copied_id = Id::unique("ask-agent-copied");
    let now = ui.input(|i| i.time);
    let copied = ui
        .data(|d| d.get_temp::<f64>(copied_id))
        .is_some_and(|t| now - t < 1.6);
    let rows = if question { 2.0 } else { 1.0 };
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), rows * ROW_H), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, "Ask your agent: copy the prompt")
    });
    let hot = resp.hovered() || (c.ring && resp.has_focus());
    row_highlight(ui, &resp, c, rect);
    let p = ui.painter();
    let x = rect.left() + 8.0;
    // The answer's line: the second of two rows, or the only one.
    let y = rect.bottom() - ROW_H * if question { 0.6 } else { 0.5 };
    if question {
        p.text(
            pos2(x, rect.top() + ROW_H * 0.55),
            Align2::LEFT_CENTER,
            "Want the advanced configuration?",
            FontId::proportional(12.5),
            c.pal.muted.0,
        );
    }
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        "Ask your agent",
        FontId::proportional(TEXT),
        c.pal.ink.0,
    );
    let (word, color) = if copied {
        ("Copied", c.pal.ink.0)
    } else {
        (
            "Copy prompt",
            if hot { c.pal.ink.0 } else { c.pal.accent.0 },
        )
    };
    p.text(
        pos2(rect.right() - 8.0, y),
        Align2::RIGHT_CENTER,
        word,
        FontId::proportional(12.5),
        color,
    );
    let resp = resp.on_hover_text(
        "Copies a prompt for Claude Code, Codex or any coding agent. It points the \
         agent at a guide that interviews you and sets ez-md up for you.",
    );
    if resp.clicked()
        && let Some(dir) = &dir
    {
        ui.ctx().copy_text(agent_prompt(dir));
        ui.data_mut(|d| d.insert_temp(copied_id, now));
    }
    if copied {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(300));
    }
}

/// The "All settings" page: its header, then its rows.
#[cfg(test)]
pub fn page(ui: &mut Ui, c: &mut Ctx, s: &mut Settings, page: &mut Page) {
    let query = header(ui, c, page);
    rows(ui, c, s, &query);
}

/// The page's header: the way back, its line and the search field, pinned
/// above the scrolling rows (drive R3-6). Returns the search.
pub fn header(ui: &mut Ui, c: &mut Ctx, page: &mut Page) -> String {
    // The keyboard starts in the search field, not on the way back (drive S2).
    let first = std::mem::take(&mut c.first);
    ui.spacing_mut().item_spacing.y = crate::style::S1;
    if nav_row(ui, c, "All settings", true) {
        *page = Page::Main;
    }
    note(
        ui,
        RichText::new("Every setting in ez-md, grouped. Changed ones are marked.")
            .size(12.0)
            .color(c.pal.muted.0),
    );
    // Review 10 N3: one field narrows the rows by label, key and help.
    // Ctrl+F focuses it (`filter_field`).
    let filter_id = Id::unique("more-filter");
    let mut query = ui
        .data(|d| d.get_temp::<String>(filter_id))
        .unwrap_or_default();
    ui.add_space(crate::style::S2);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let out = crate::style::field(
            ui,
            TextEdit::singleline(&mut query)
                .id(filter_field())
                .hint_text("Find a setting")
                // One width, whatever the search shows (R-Q14), ending on the
                // rows' 8 px right inset (review 6 A7).
                .desired_width(crate::settings_ui::WIDTH - 16.0),
        );
        if first {
            out.response.response.request_focus();
            // An old search comes back selected, so typing replaces it (drive S23).
            let mut st = out.state.clone();
            let all = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(query.chars().count()),
            );
            st.cursor.set_char_range(Some(all));
            st.store(ui.ctx(), filter_field());
        }
        crate::text_menu::attach(ui, &out, &mut query, false, false, None, false);
        // The field draws its own focus stroke; this only records the stop.
        c.stop(&out.response.response);
    });
    ui.data_mut(|d| d.insert_temp(filter_id, query.clone()));
    query
}

/// The page's rows for the search `query`.
pub fn rows(ui: &mut Ui, c: &mut Ctx, s: &mut Settings, query: &str) {
    // R-Q17: the Reading font row's empty value reads as the popup's does.
    let label = crate::settings_ui::reading_label(s);
    ui.data_mut(|d| d.insert_temp(Id::unique("reading-label"), label));
    // What a "Follow" switch turned off starts from: the value it followed
    // (round 16 S2).
    let follows = f64::from(s.typography.word_space());
    ui.data_mut(|d| d.insert_temp(Id::unique(("follows", "typography.word_spacing")), follows));
    ui.spacing_mut().item_spacing.y = crate::style::S1;
    // Notices go under the field, so one appearing never moves it (R-Q14).
    broken_note(ui, c);
    let info = info(ui.ctx());
    if !info.notices.is_empty() {
        section(ui, c, "Could not be used");
        for n in &info.notices {
            // One left edge for every wrapped line (drive N2).
            note(ui, RichText::new(n).size(12.0).color(c.pal.danger.0));
        }
    }
    if query.trim().is_empty() {
        profile_row(ui, c, s, true);
    }
    // Profile's caption now always holds text (R-Q26), so the first group
    // takes the same break as every other.
    let mut gap = true;

    let Ok(before) = serde_json::to_value(&*s) else {
        return;
    };
    let defaults = serde_json::to_value(Settings::default()).unwrap_or_default();
    let mut v = before.clone();
    let mut group = "";
    let mut shown = 0;
    // Kept by the app or edited through the agent: named with what they do,
    // so the page still holds every setting (R-M1).
    let mut kept = Vec::new();
    for m in meta::SETTINGS {
        if !matches(m, query) {
            continue;
        }
        if m.kind == Kind::Colors || (m.path == "profile" && !s.profiles.is_empty()) {
            continue;
        }
        // R-Q30: the spell check language is for agents to set.
        if matches!(m.kind, Kind::Internal | Kind::Profiles)
            || m.path == "profile"
            || m.path == "spell_language"
        {
            kept.push(m);
            continue;
        }
        if m.group != group {
            group = m.group;
            group_title(ui, c, group, std::mem::replace(&mut gap, true));
        }
        let Some(slot) = m.path.split('.').try_fold(&mut v, |v, k| v.get_mut(k)) else {
            continue;
        };
        let default = m.path.split('.').try_fold(&defaults, |v, k| v.get(k));
        setting(ui, c, m, slot, default, &info.themes);
        shown += 1;
    }
    if !kept.is_empty() {
        group_title(ui, c, "Kept by the app and your agent", true);
        for m in &kept {
            note(ui, RichText::new(m.label).size(TEXT).color(c.pal.ink.0));
            note(
                ui,
                RichText::new(meta::page_help(m.path, m.help))
                    .size(12.0)
                    .color(c.pal.muted.0),
            );
        }
        shown += kept.len();
    }
    if query.trim().is_empty() {
        colors(ui, c, &mut v);
        files(ui, c, info.dir.as_deref());
        about(ui, c);
    } else if shown == 0 {
        // One muted line under the field (R-Q14).
        note(
            ui,
            RichText::new("No settings match. Esc clears the search.")
                .size(12.0)
                .color(c.pal.muted.0),
        );
    }

    if v != before
        && let Ok(mut next) = serde_json::from_value::<Settings>(v)
    {
        next.no_save = s.no_save;
        next.kept = std::mem::take(&mut s.kept);
        *s = next;
    }
}

/// A line of text that wraps inside the 8 pt indent, not back to the edge.
fn note(ui: &mut Ui, text: RichText) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.add(egui::Label::new(text).wrap());
    });
}

/// A group heading on this page: ink at 13 pt with room above, so the groups
/// read as groups in a long scroll (review 10 N3).
/// `gap`: the room above, unless something before already stands for it.
fn group_title(ui: &mut Ui, c: &Ctx, title: &str, gap: bool) {
    if gap {
        ui.add_space(crate::style::S4);
    }
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(13.0).strong().color(c.pal.ink.0));
    });
    ui.add_space(2.0);
}

/// The value column's width.
const VALUE_W: f32 = 150.0;

/// A row's Reset: its slot is kept on every row, shown or not.
fn reset_button() -> egui::Button<'static> {
    egui::Button::new(RichText::new("Reset").size(12.0)).frame(false)
}

/// Runs `reset` (the row's Reset, right to left) and returns the value
/// column's width less what it took, so a changed row's value keeps its
/// left edge on the column.
fn value_width(ui: &mut Ui, reset: impl FnOnce(&mut Ui)) -> f32 {
    let before = ui.available_width();
    reset(ui);
    (VALUE_W - (before - ui.available_width())).max(60.0)
}

/// A row's hover help: the page's sentence and its default as the row shows it.
fn row_help(m: &meta::Meta, default: Option<&Value>) -> String {
    format!(
        "{} Default: {}.",
        meta::page_help(m.path, m.help),
        default.map_or(String::new(), |d| shown(m, d))
    )
}

/// A Heading sizes chip's hover help: which heading, what it counts, and
/// its own default (round 16 N3).
fn chip_help(m: &meta::Meta, i: usize, default: Option<&Value>) -> String {
    let d = (default.and_then(|d| d.get(i)))
        .map_or(String::new(), |d| shown(m, &Value::Array(vec![d.clone()])));
    format!("H{}, as a multiple of the text size. Default: {d}.", i + 1)
}

/// One row: the label on the left, a control for its kind on the right. A
/// value that differs from `default` carries an accent mark at the left edge
/// and a "Reset" (review 09 S10).
fn setting(
    ui: &mut Ui,
    c: &mut Ctx,
    m: &meta::Meta,
    v: &mut Value,
    default: Option<&Value>,
    themes: &[(String, crate::theme::Palette)],
) {
    let changed = default.is_some_and(|d| d != v);
    let help = row_help(m, default);
    let mut reset = false;
    let mut caption: Option<(String, egui::Color32)> = None;
    // The field the caption describes.
    let mut field: Option<egui::Rect> = None;
    // Every row keeps the Reset slot, shown or not, so a field never
    // narrows under the pointer when its value changes (drive S11b). The
    // slot is kept first; the button goes in after the control, so Tab
    // reaches the control before its Reset (drive V6).
    let button = reset_button;
    let reset_slot = |ui: &mut Ui| ui.add_visible(false, button()).rect;
    // Reset hands the focus to the row's control, not to nothing (drive V6).
    let reset_button = |ui: &mut Ui, slot: egui::Rect, control: Option<Id>, reset: &mut bool| {
        if changed {
            let r = ui
                .place(slot, button())
                .on_hover_text("Back to the default");
            focus_ring(ui, &r, c, r.rect);
            if r.clicked() {
                *reset = true;
                if let Some(id) = control {
                    ui.memory_mut(|m| m.request_focus(id));
                }
            }
        }
    };
    let resp = match m.kind {
        Kind::Scale => {
            let mut slot = egui::Rect::NOTHING;
            let r = row(ui, c, m.label, |ui| slot = reset_slot(ui));
            // Review 10 N5: each chip says which heading it sizes.
            // The last pill ends where every value does: one gap short of
            // the Reset column (final review G5).
            let end = slot.left() - ui.spacing().item_spacing.x;
            ui.horizontal_top(|ui| {
                ui.add_space(8.0);
                // Six equal columns of one pill width, each set right, with
                // its unit, as every value pill on the page (finish review 3).
                // The pill fits "1.15x"; its inset gives way before the
                // gutters go under S1, so gutters stay even (final review N1).
                let span = end - ui.cursor().left();
                let font = egui::TextStyle::Button.resolve(ui.style());
                let fit = ui.fonts_mut(|f| {
                    f.layout_no_wrap("1.15x".into(), font, egui::Color32::WHITE)
                        .size()
                        .x
                });
                let room = (span - 5.0 * crate::style::S1) / 6.0;
                let pad = ((room - fit) / 2.0).clamp(0.0, ui.spacing().button_padding.x);
                let w = fit + 2.0 * pad;
                ui.spacing_mut().item_spacing.x = (span - 6.0 * w) / 5.0;
                ui.spacing_mut().button_padding.x = pad;
                ui.spacing_mut().interact_size.x = w;
                let column = egui::Layout::top_down(egui::Align::Max);
                for (i, h) in ["H1", "H2", "H3", "H4", "H5", "H6"].iter().enumerate() {
                    ui.allocate_ui_with_layout(vec2(w, 0.0), column, |ui| {
                        // Ends where the value does, inside the pill's inset (review 10 K1).
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(pad);
                            ui.label(RichText::new(*h).size(11.0).color(c.pal.tab_inactive.0));
                        });
                        let mut x = v[i].as_f64().unwrap_or(1.0);
                        let r = ui
                            .add(
                                DragValue::new(&mut x)
                                    .range(0.3..=6.0)
                                    .speed(0.01)
                                    .suffix("x")
                                    .custom_formatter(|n, _| short(n)),
                            )
                            .on_hover_text(chip_help(m, i, default));
                        focus_ring(ui, &r, c, r.rect);
                        v[i] = x.into();
                    });
                }
            });
            reset_button(ui, slot, c.stops.get().1, &mut reset);
            r
        }
        Kind::Chords | Kind::Words => row(ui, c, m.label, |ui| {
            let mut slot = egui::Rect::NOTHING;
            let width = value_width(ui, |ui| slot = reset_slot(ui));
            field = Some(list_edit(ui, c, m, v, width, &mut caption));
            reset_button(ui, slot, c.stops.get().1, &mut reset);
        }),
        _ => row(ui, c, m.label, |ui| {
            let mut slot = egui::Rect::NOTHING;
            let width = value_width(ui, |ui| slot = reset_slot(ui));
            let r = control(ui, c, m, v, themes, width);
            if let Some(r) = r {
                field = Some(r.rect);
                let out = ui.data(|d| d.get_temp::<i8>(Id::unique(("num-out", m.path))));
                let bad = r.has_focus() && m.range().is_some() && out.unwrap_or(0) != 0;
                // A text field draws its own focus stroke (R-T2); an out of
                // range number shows the danger outline in its ring's place.
                if m.kind == Kind::OptText || bad {
                    c.stop(&r);
                } else {
                    focus_ring(ui, &r, c, r.rect);
                }
                // A number being typed says its range: egui clamps or drops
                // what is out of it (drive S7).
                if r.has_focus()
                    && let Some((lo, hi)) = m.range()
                {
                    let (scale, suffix) = unit(m.path).unwrap_or((1.0, ""));
                    // "x", not "x text size": the field beside it says the rest.
                    let suffix = suffix.trim_end_matches(" text size");
                    let (lo, hi) = (short(lo * scale), short(hi * scale));
                    caption = Some(match out.unwrap_or(0) {
                        0 => (
                            format!("From {lo}{suffix} to {hi}{suffix}"),
                            c.pal.tab_inactive.0,
                        ),
                        o => {
                            // Outlined where the focus ring would be (drive S7).
                            ui.painter().rect_stroke(
                                r.rect.expand(1.0),
                                crate::style::control(ui.visuals()).saturating_add(1),
                                Stroke::new(crate::style::FOCUS_WIDTH, c.pal.danger.0),
                                egui::StrokeKind::Outside,
                            );
                            let said = if o > 0 {
                                format!("Up to {hi}{suffix}")
                            } else {
                                format!("At least {lo}{suffix}")
                            };
                            (said, c.pal.danger.0)
                        }
                    });
                }
                r.on_hover_text(&help);
            }
            reset_button(ui, slot, c.stops.get().1, &mut reset);
        }),
    };
    let resp = resp.on_hover_text(&help);
    if changed {
        let r = resp.rect;
        ui.painter().line_segment(
            [
                pos2(r.left() + 2.0, r.top() + 5.0),
                pos2(r.left() + 2.0, r.bottom() - 5.0),
            ],
            Stroke::new(2.0, c.pal.accent.0),
        );
    }
    // Beside the field it describes, ending 8 pt short of it, in the row's
    // own height: it never covers another row or moves one (R-Q14). Where
    // the label leaves no room, it takes the label's place while it shows.
    if let (Some((text, color)), Some(field)) = (caption, field) {
        let p = ui.painter();
        let label = p
            .layout_no_wrap(m.label.into(), FontId::proportional(TEXT), color)
            .size()
            .x;
        let (left, right) = (resp.rect.left() + 8.0, field.left() - crate::style::S2);
        let mut g = p.layout_no_wrap(text.clone(), FontId::proportional(12.0), color);
        // "Not a shortcut: Ctrl+Banana" loses its item when short of room:
        // the outlined field shows it.
        if let Some((short, _)) = text.split_once(": ").filter(|_| right - g.size().x < left) {
            g = p.layout_no_wrap(short.into(), FontId::proportional(12.0), color);
        }
        let w = g.size().x;
        let words = ui.data(|d| d.get_temp::<egui::Rect>(Id::unique(("words", m.path))));
        let fill = crate::style::panel_frame(ui.style(), crate::style::Touch::None).fill;
        let y = field.center().y - g.size().y / 2.0;
        let x = match words.filter(|r| right - w < left && r.left() > field.right()) {
            // No room on the left: over the switch's words, right of the field.
            Some(r) if r.width() >= w => {
                p.rect_filled(r.expand(1.0), 0.0, fill);
                r.left()
            }
            _ => {
                if right - w < left + label + crate::style::S2 {
                    let cover = egui::Rect::from_x_y_ranges(left..=right, resp.rect.y_range());
                    p.rect_filled(cover, 0.0, fill);
                }
                right - w
            }
        };
        p.galley(pos2(x, y), g, color);
    }
    if reset && let Some(d) = default {
        *v = d.clone();
        ui.data_mut(|d| d.remove::<String>(Id::unique(("list-edit", m.path))));
    }
}

/// A stored value as the row shows it, with its unit: "16 pt", "100%".
/// What a row with no value (null) reads: its switch's words.
fn auto_label(path: &str) -> &'static str {
    match path {
        "typography.word_spacing" => "Follow text spacing",
        // The empty field shows the reading face's name (R-Q17).
        "body_font" => "the reading face",
        _ => "Automatic",
    }
}

/// Whether zero reads "Normal" on this row, as in the popup (drive V10).
fn reads_normal(path: &str) -> bool {
    path.starts_with("typography.")
        && unit(path).is_some_and(|(_, s)| s == "x text size" || s == "%")
}

fn shown(m: &meta::Meta, v: &Value) -> String {
    match (v, unit(m.path)) {
        (Value::Number(n), _) if n.as_f64() == Some(0.0) && reads_normal(m.path) => {
            "Normal".to_owned()
        }
        (Value::Number(n), Some((scale, suffix))) => {
            format!("{}{suffix}", short(n.as_f64().unwrap_or(0.0) * scale))
        }
        (Value::Null, _) => auto_label(m.path).to_owned(),
        (Value::Bool(b), _) => if *b { "on" } else { "off" }.to_owned(),
        (Value::String(s), _) if matches!(m.kind, Kind::Choice(_)) => word_label(s),
        (Value::String(s), _) => s.clone(),
        (Value::Array(a), _) if a.is_empty() => "none".to_owned(),
        // Heading sizes read as their chips do: "2x".
        (Value::Array(a), u) => a
            .iter()
            .map(|x| {
                let (scale, suffix) = u.unwrap_or((1.0, ""));
                let suffix = suffix.trim_end_matches(" text size");
                x.as_str().map_or_else(
                    || format!("{}{suffix}", short(x.as_f64().unwrap_or(0.0) * scale)),
                    str::to_owned,
                )
            })
            .collect::<Vec<_>>()
            .join(", "),
        (other, _) => other.to_string(),
    }
}

fn control(
    ui: &mut Ui,
    c: &Ctx,
    m: &meta::Meta,
    v: &mut Value,
    themes: &[(String, crate::theme::Palette)],
    width: f32,
) -> Option<egui::Response> {
    // Shown in the row's unit (review 10 N2): a stored 0.16 reads "16%".
    let (scale, suffix) = unit(m.path).unwrap_or((1.0, ""));
    let num = |ui: &mut Ui, x: &mut f64, lo: f64, hi: f64, int: bool| {
        let mut shown = *x * scale;
        let (lo, hi) = (lo * scale, hi * scale);
        let speed = ((hi - lo) / 300.0).clamp(0.005, 10.0);
        // What was typed, against the range: a number outside it is not
        // applied, and the row says so (drive N9, S7).
        let typed = std::cell::Cell::new(None);
        // No extra spacing reads "Normal", as in the popup, not "0x text size" (drive V10).
        let normal = reads_normal(m.path) && shown == 0.0;
        let d = DragValue::new(&mut shown)
            .range(lo..=hi)
            .speed(speed)
            .suffix(if normal { "" } else { suffix })
            .custom_parser(|t| {
                let t: String = (t.chars())
                    .filter(|c| !c.is_whitespace())
                    .map(|c| if c == '\u{2212}' { '-' } else { c })
                    .collect();
                let n = t.parse::<f64>().ok();
                typed.set(Some(n.map_or(0, |n| (n > hi) as i8 - (n < lo) as i8)));
                n.filter(|n| (lo..=hi).contains(n))
            });
        let out = Id::unique(("num-out", m.path));
        // Out of range, the row's danger outline is the field's only ring.
        let bad = ui.data(|d| d.get_temp::<i8>(out)).unwrap_or(0) != 0;
        let r = ui
            .scope(|ui| {
                if bad {
                    ui.visuals_mut().selection.stroke = Stroke::NONE;
                }
                ui.add(if int {
                    d.fixed_decimals(0)
                } else {
                    d.custom_formatter(|n, _| match normal && n == 0.0 {
                        true => "Normal".to_owned(),
                        false => short(n),
                    })
                })
            })
            .inner;
        match typed.get() {
            Some(t) if r.has_focus() => ui.data_mut(|d| {
                d.insert_temp(out, t);
            }),
            _ if !r.has_focus() => ui.data_mut(|d| {
                d.remove::<i8>(out);
            }),
            _ => {}
        }
        *x = shown / scale;
        r
    };
    match m.kind {
        Kind::Bool => {
            let mut b = v.as_bool().unwrap_or(false);
            toggle(ui, c, &mut b, m.label);
            *v = b.into();
            None
        }
        Kind::Num(lo, hi) => {
            let mut x = v.as_f64().unwrap_or(lo);
            let before = x;
            let r = num(ui, &mut x, lo, hi, false);
            // Unscaling can wobble the last bit; keep the stored value unless edited.
            if r.changed() {
                *v = x.into();
            } else {
                *v = before.into();
            }
            Some(r)
        }
        Kind::Int(lo, hi) => {
            let mut x = v.as_f64().unwrap_or(lo);
            let r = num(ui, &mut x, lo, hi, true);
            *v = (x.round() as i64).into();
            Some(r)
        }
        Kind::OptNum(lo, hi) => {
            // Right to left: the switch for null, then the number when it is
            // off. The switch says what null follows (a11y AE-12).
            let follows = auto_label(m.path);
            let mut auto = v.is_null();
            toggle(ui, c, &mut auto, follows);
            // With the number showing, the first word is enough beside the
            // switch, so the row's label keeps one line (round 16 S2).
            let shown = match auto {
                true => follows,
                false => follows.split(' ').next().unwrap_or(follows),
            };
            let words = ui.label(RichText::new(shown).size(12.0).color(c.pal.tab_inactive.0));
            // Where a range caption may stand in for them (`setting`).
            ui.data_mut(|d| d.insert_temp(Id::unique(("words", m.path)), words.rect));
            if auto {
                *v = Value::Null;
                None
            } else {
                let follows = ui.data(|d| d.get_temp::<f64>(Id::unique(("follows", m.path))));
                let mut x = v.as_f64().unwrap_or(follows.unwrap_or(lo).clamp(lo, hi));
                let r = num(ui, &mut x, lo, hi, false);
                *v = x.into();
                Some(r)
            }
        }
        Kind::OptText => {
            let mut t = v.as_str().unwrap_or("").to_owned();
            let hint = (m.path.ends_with("body_font"))
                .then(|| ui.data(|d| d.get_temp::<String>(Id::unique("reading-label"))))
                .flatten()
                .unwrap_or_else(|| "Automatic".to_owned());
            let out = crate::style::field(
                ui,
                TextEdit::singleline(&mut t)
                    .hint_text(hint)
                    .desired_width(width),
            );
            crate::text_menu::attach(ui, &out, &mut t, false, false, None, false);
            let r = out.response.response;
            *v = if t.trim().is_empty() {
                Value::Null
            } else {
                t.into()
            };
            Some(r)
        }
        Kind::Choice(words) => {
            let mut cur = words
                .iter()
                .copied()
                .find(|w| v.as_str() == Some(*w))
                .unwrap_or(words[0]);
            // Words in the main page's capitals, not stored values (drive S13).
            let labels: Vec<String> = words.iter().map(|w| word_label(w)).collect();
            let choices: Vec<(&str, &str)> = (words.iter().copied())
                .zip(labels.iter().map(String::as_str))
                .collect();
            segmented(ui, c, &mut cur, &choices);
            *v = cur.into();
            None
        }
        Kind::Theme => {
            let mut t = v.as_str().unwrap_or("Light").to_owned();
            crate::settings_ui::combo_style(ui, c);
            let r = ComboBox::from_id_salt(m.path)
                .icon(crate::settings_ui::chevron(c))
                .selected_text(RichText::new(&t).size(TEXT))
                .width(width)
                .show_ui(ui, |ui| {
                    for (n, _) in themes {
                        ui.selectable_value(&mut t, n.clone(), n);
                    }
                })
                .response;
            *v = t.into();
            Some(r)
        }
        _ => None,
    }
}

/// A list of chords or words as one line of text, comma separated. The text
/// is kept while it is being typed and stored when the field lets go, if every
/// item is valid;
/// until then the field is outlined in the error color.
fn list_edit(
    ui: &mut Ui,
    c: &Ctx,
    m: &meta::Meta,
    v: &mut Value,
    width: f32,
    caption: &mut Option<(String, egui::Color32)>,
) -> egui::Rect {
    let shown = v
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let id = Id::unique(("list-edit", m.path));
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or(shown);
    // Wide enough for its whole value: "Ctrl+Equals, Ctrl+Plus" was cut (drive V10).
    let font = egui::TextStyle::Body.resolve(ui.style());
    let need = (ui.painter())
        .layout_no_wrap(text.clone(), font, egui::Color32::PLACEHOLDER)
        .size()
        .x;
    let out = crate::style::field(
        ui,
        TextEdit::singleline(&mut text)
            .id(id.with("field"))
            .desired_width(width.max(need + 2.0 * crate::style::S2 + 2.0)),
    );
    crate::text_menu::attach(ui, &out, &mut text, false, false, None, false);
    let r = (out.response.response).on_hover_text(meta::page_help(m.path, m.help));
    let items: Vec<&str> = text
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect();
    let bad = (m.kind == Kind::Chords)
        .then(|| (items.iter()).find(|t| t.parse::<crate::config::shortcuts::Chord>().is_err()))
        .flatten();
    let ok = bad.is_none();
    // Stored when the field lets go (Enter or focus elsewhere), never mid-word:
    // typing "Escape" once bound "E" (review 09 S3).
    if ok && !r.has_focus() {
        *v = Value::from(
            items
                .iter()
                .map(|t| match t.parse::<crate::config::shortcuts::Chord>() {
                    Ok(ch) if m.kind == Kind::Chords => ch.to_string(),
                    _ => t.to_string(),
                })
                .collect::<Vec<_>>(),
        );
    } else if !ok {
        ui.painter().rect_stroke(
            r.rect.expand(1.0),
            crate::style::control(ui.visuals()).saturating_add(1),
            Stroke::new(1.0, c.pal.danger.0),
            egui::StrokeKind::Outside,
        );
    }
    // A chord that does not parse stays, said, until fixed (drive S7).
    if let Some(bad) = bad {
        *caption = Some((format!("Not a shortcut: {bad}"), c.pal.danger.0));
    }
    if r.has_focus() || !ok {
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    c.stop(&r);
    r.rect
}

/// Palette roles over the theme: each a color button that writes to `colors`,
/// with "Reset" while the role is overridden.
fn colors(ui: &mut Ui, c: &mut Ctx, v: &mut Value) {
    section(ui, c, "Colors over the theme");
    let pal = serde_json::to_value(c.pal).unwrap_or_default();
    // The theme's own shadow, under any override (R-T2).
    let theme_own = v.get("theme").and_then(Value::as_str).and_then(|name| {
        let info = crate::config::runtime::info(ui.ctx());
        let found = info.themes.iter().find(|(n, _)| n == name);
        found.map(|(_, p)| p.shadow)
    });
    for (path, label, help) in meta::PALETTE {
        let key = |o: &mut serde_json::Map<String, Value>| -> Option<Value> {
            match path.split_once('.') {
                Some((a, b)) => o.get(a).and_then(|x| x.get(b)).cloned(),
                None => o.get(*path).cloned(),
            }
        };
        let Some(colors) = v.get_mut("colors").and_then(Value::as_object_mut) else {
            return;
        };
        let overridden = key(colors).is_some();
        let theme_value = path.split('.').fold(&pal, |x, k| &x[k]).clone();
        let mut set: Option<Option<Value>> = None;
        let r = row(ui, c, label, |ui| {
            if overridden {
                let r = ui
                    .add(egui::Button::new(RichText::new("Reset").size(12.0)).frame(false))
                    .on_hover_text("Use the theme's color");
                focus_ring(ui, &r, c, r.rect);
                if r.clicked() {
                    set = Some(None);
                }
            }
            match theme_value {
                Value::Bool(mut b) => {
                    toggle(ui, c, &mut b, label);
                    if Value::Bool(b) != theme_value {
                        set = Some(Some(b.into()));
                    }
                }
                // The panel shadow is on or off here; its colour is a theme file's (R-T2).
                Value::String(ref v) if *path == "shadow" => {
                    let was = v != "none";
                    let mut on = was;
                    toggle(ui, c, &mut on, label);
                    if on != was {
                        set = Some(shadow_switch(on, overridden, theme_own, c.pal.dark));
                    }
                }
                _ => {
                    let shown = theme_value
                        .as_str()
                        .and_then(parse_hex)
                        .unwrap_or_else(|| derived(c, path));
                    let mut rgb = shown;
                    let r = egui::widgets::color_picker::color_edit_button_srgb(ui, &mut rgb);
                    focus_ring(ui, &r, c, r.rect);
                    r.on_hover_text(meta::page_help(path, help));
                    if rgb != shown {
                        set = Some(Some(
                            format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]).into(),
                        ));
                    }
                }
            }
        });
        if *path == "shadow" {
            // The switch has no colour button to carry the help (R-T2).
            r.on_hover_text(meta::page_help(path, help));
        }
        if let Some(new) = set {
            write_role(colors, path, new);
        }
    }
}

/// What the shadow switch writes to `colors.shadow` (`None` removes the
/// override): off is "none"; on drops an override only when the theme's own
/// shadow (`theme_own`) is visible, otherwise writes the built-in shade.
fn shadow_switch(
    on: bool,
    overridden: bool,
    theme_own: Option<crate::theme::Shade>,
    dark: bool,
) -> Option<Value> {
    let built_in = match dark {
        true => crate::theme::SHADE_DARK,
        false => crate::theme::SHADE_LIGHT,
    };
    let theme_has_one = theme_own.is_some_and(|s| s != crate::theme::Shade::NONE);
    match (on, overridden && theme_has_one) {
        (false, _) => Some("none".into()),
        (true, true) => None,
        (true, false) => serde_json::to_value(built_in).ok(),
    }
}

/// Whether a row matches the filter: its label, key or help contains every word
/// of the query, case ignored. An empty query matches everything.
fn matches(m: &meta::Meta, query: &str) -> bool {
    let hay = format!("{} {} {}", m.label, m.path, m.help).to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|w| hay.contains(w))
}

/// How a number row reads: the shown value is the stored one times `scale`,
/// followed by `suffix`, so both pages say "16 pt", "100%", "70 characters"
/// (review 10 N2).
fn unit(path: &str) -> Option<(f64, &'static str)> {
    let (group, key) = path.split_once('.').unwrap_or(("", path));
    Some(match (group, key) {
        (_, "zoom" | "zoom_step") => (100.0, "%"),
        (_, "line_width") => (1.0, " characters"),
        (_, "tab_width") => (1.0, " spaces"),
        ("typography", "heading_scale") => (1.0, "x text size"),
        // In percent, as the popup's Text spacing reads (round 15 S2).
        ("typography", "letter_spacing" | "word_spacing") => (100.0, "%"),
        ("typography", k) if k.ends_with("line_height") => (1.0, "x"),
        ("typography", _) => (1.0, "x text size"),
        ("corner", _) | ("frame", "outline_tint") => (100.0, "%"),
        ("timing", _) => (1.0, " s"),
        ("files", "max_file_mb") => (1.0, " MB"),
        ("files", "live_max_kb") => (1.0, " KB"),
        ("" | "layout" | "bar" | "frame" | "startup", _) => (1.0, " pt"),
        _ => return None,
    })
}

/// How a stored choice reads: "system" is "System", "caret_block" is
/// "With the caret".
fn word_label(w: &str) -> String {
    if w == "caret_block" {
        return "With the caret".to_owned();
    }
    let w = w.replace('_', " ");
    let mut cs = w.chars();
    cs.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(cs).collect())
}

/// A number in its shortest form, at most two decimals: 16, 1.55, 0.1.
fn short(n: f64) -> String {
    let s = format!("{n:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The color a null role (a corner, rules) draws with.
fn derived(c: &Ctx, path: &str) -> [u8; 3] {
    let col = if path == "syntax.rule" {
        c.pal.syntax.marker.0
    } else if path == "corner_outer" {
        c.pal.accent.0
    } else {
        crate::corner::flap(c.pal)
    };
    [col.r(), col.g(), col.b()]
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let d = s.strip_prefix('#')?;
    let n = u32::from_str_radix(d, 16).ok().filter(|_| d.len() == 6)?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// Sets (or with `None` removes) a role in the `colors` object; `syntax.x`
/// roles live in a nested `syntax` object.
fn write_role(colors: &mut serde_json::Map<String, Value>, path: &str, new: Option<Value>) {
    match (path.split_once('.'), new) {
        (Some((a, b)), Some(x)) => {
            let inner = colors
                .entry(a)
                .or_insert_with(|| Value::Object(Default::default()));
            if let Some(o) = inner.as_object_mut() {
                o.insert(b.into(), x);
            }
        }
        (Some((a, b)), None) => {
            if let Some(o) = colors.get_mut(a).and_then(Value::as_object_mut) {
                o.remove(b);
                if o.is_empty() {
                    colors.remove(a);
                }
            }
        }
        (None, Some(x)) => {
            colors.insert(path.into(), x);
        }
        (None, None) => {
            colors.remove(path);
        }
    }
}

/// Where the files live, for a person who wants to edit them by hand.
fn files(ui: &mut Ui, c: &Ctx, dir: Option<&Path>) {
    let Some(dir) = dir else { return };
    section(ui, c, "Files");
    let line = |ui: &mut Ui, t: String| {
        // As `note`: a horizontal row wraps inside the indent (round 14 N2).
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.add(
                egui::Label::new(RichText::new(t).size(12.0).color(c.pal.muted.0))
                    .wrap()
                    .selectable(true),
            );
        });
    };
    line(
        ui,
        format!("Settings: {}", dir.join("settings.json").display()),
    );
    line(ui, format!("Themes: {}", dir.join("themes").display()));
    line(
        ui,
        "Changes to these files apply as soon as they are saved.".to_owned(),
    );
    ui.add_space(4.0);
}

/// The running version and where newer ones are, last on the page.
fn about(ui: &mut Ui, c: &Ctx) {
    section(ui, c, "About");
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION")))
                .size(12.0)
                .color(c.pal.muted.0),
        );
    });
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.hyperlink_to(
            RichText::new("See releases on GitHub").size(12.0),
            RELEASES_URL,
        );
    });
    ui.add_space(4.0);
}

/// Where new versions are published; the app itself never goes online.
const RELEASES_URL: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");

/// The All settings filter field: Ctrl+F focuses it while that page is open.
pub fn filter_field() -> Id {
    Id::unique("more-filter").with("field")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Round 14 N2: a Files path that wraps keeps every line at or right
    /// of where its label starts, not 8 px out to the left of it.
    #[test]
    fn a_wrapped_files_path_keeps_its_indent() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let dir = Path::new("D:/portable/ez-md/config/profiles/a-long-folder-name/kept-here");
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(328.0, 600.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let c = Ctx {
                pal: &pal,
                ring: false,
                first: false,
                stops: Default::default(),
            };
            files(ui, &c, Some(dir));
        });
        out.textures_delta.clear();
        let mut checked = 0;
        for s in &out.shapes {
            if let egui::Shape::Text(t) = &s.shape
                && (t.galley.text().starts_with("Settings:")
                    || t.galley.text().starts_with("Themes:"))
            {
                let rows = &t.galley.rows;
                assert!(rows.len() > 1, "no wrap: {}", t.galley.text());
                let left = |r: &egui::epaint::text::PlacedRow| t.pos.x + r.glyphs[0].pos.x;
                let label = left(&rows[0]);
                for r in rows.iter().skip(1) {
                    let x = left(r);
                    assert!(
                        x >= label - 0.5,
                        "a line at {x} left of its label at {label}"
                    );
                }
                checked += 1;
            }
        }
        assert_eq!(checked, 2);
    }

    /// R-Q17: with no family named, All settings' Reading font shows what
    /// the popup's Reading font shows (Serif or Sans), never "Automatic".
    #[test]
    fn the_reading_font_row_shows_the_popups_value() {
        for face in [
            crate::settings::ReadingFace::Serif,
            crate::settings::ReadingFace::Sans,
        ] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            let pal = crate::theme::builtin("Light");
            let mut s = Settings {
                reading_face: face,
                ..Default::default()
            };
            let want = crate::settings_ui::reading_label(&s);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 40_000.0),
                )),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                page(ui, &mut c, &mut s, &mut Page::All);
            });
            full.textures_delta.clear();
            fn lines(shape: &egui::Shape, out: &mut Vec<String>) {
                match shape {
                    egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| lines(s, out)),
                    _ => {}
                }
            }
            let mut drawn = Vec::new();
            for c in &full.shapes {
                lines(&c.shape, &mut drawn);
            }
            let at = drawn
                .iter()
                .position(|l| l == "Reading font")
                .expect("no row");
            assert_eq!(
                drawn[at + 1..].iter().find(|l| !l.is_empty()),
                Some(&want),
                "{face:?}: {:?}",
                &drawn[at..at + 3]
            );
        }
    }
    use serde_json::json;

    #[test]
    fn the_prompt_names_the_guide_by_full_path() {
        let dir = Path::new("cfg").join("ez-md");
        let p = agent_prompt(&dir);
        assert!(p.starts_with("Read "));
        assert!(p.contains(&dir.join("AGENT_GUIDE.md").display().to_string()));
        assert!(p.ends_with("configure ez-md for me."));
    }

    #[test]
    fn roles_are_written_and_reset_in_place() {
        let mut o = serde_json::Map::new();
        write_role(&mut o, "accent", Some(json!("#010203")));
        write_role(&mut o, "syntax.link", Some(json!("#040506")));
        assert_eq!(
            Value::Object(o.clone()),
            json!({"accent": "#010203", "syntax": {"link": "#040506"}})
        );
        write_role(&mut o, "syntax.link", None);
        write_role(&mut o, "accent", None);
        assert!(o.is_empty());
        assert_eq!(parse_hex("#0A0B0C"), Some([10, 11, 12]));
        assert_eq!(parse_hex("red"), None);
        assert_eq!(
            (short(16.0), short(1.55), short(0.1), short(0.126)),
            ("16".into(), "1.55".into(), "0.1".into(), "0.13".into())
        );
    }

    /// Round 14 S1: All settings' hover help speaks the page, not
    /// settings.json: no null, true, false, egui, #RRGGBB or quoted stored
    /// word, and every switch row says what on and off do.
    #[test]
    fn page_help_speaks_the_page_not_the_file() {
        let defaults = serde_json::to_value(Settings::default()).unwrap();
        let mut all: Vec<(String, String, bool)> = Vec::new();
        for m in meta::SETTINGS {
            let d = m.path.split('.').try_fold(&defaults, |v, k| v.get(k));
            all.push((m.path.into(), row_help(m, d), m.kind == Kind::Bool));
        }
        for (p, _, help) in meta::PALETTE {
            let switch = matches!(*p, "dark" | "quote_italic" | "shadow");
            all.push((p.to_string(), meta::page_help(p, help).into(), switch));
        }
        for (path, help, switch) in &all {
            let words: Vec<&str> = help.split(|c: char| !c.is_alphanumeric()).collect();
            for bad in ["null", "true", "false", "egui", "RRGGBB", "RRGGBBAA"] {
                assert!(!words.contains(&bad), "{path}: {bad} in {help}");
            }
            for q in help.split('"').skip(1).step_by(2) {
                assert!(
                    !q.starts_with(char::is_lowercase),
                    "{path}: \"{q}\" in {help}"
                );
            }
            if *switch {
                assert!(
                    words.contains(&"On") || words.contains(&"Off"),
                    "{path}: a switch whose help names no on or off: {help}"
                );
            }
        }
        let ws = meta::find("typography.word_spacing").unwrap();
        let d = &defaults["typography"]["word_spacing"];
        let help = row_help(ws, Some(d));
        assert!(help.ends_with("Default: Follow text spacing."), "{help}");
        // Round 15 S2, N1: every default reads as its control shows it.
        let help_of = |p: &str| all.iter().find(|(q, _, _)| q == p).unwrap().1.clone();
        for (path, help, _) in &all {
            assert!(!help.contains("Default: ."), "{path}: {help}");
            assert!(!help.contains("0x text size."), "{path}: {help}");
        }
        for (path, end) in [
            ("typography.letter_spacing", "Default: Normal."),
            ("shortcuts.mode_source", "Default: none."),
            ("shortcuts.mode_read", "Default: none."),
            (
                "typography.heading_scale",
                "Default: 2x, 1.6x, 1.3x, 1.15x, 1x, 0.9x.",
            ),
            ("body_font", "Default: the reading face."),
        ] {
            let help = help_of(path);
            assert!(help.ends_with(end), "{path}: {help}");
        }
        // Text spacing reads as the popup reads it: "12%".
        let ls = meta::find("typography.letter_spacing").unwrap();
        assert_eq!(shown(ls, &json!(0.12)), "12%");
        assert!(help_of("typography.letter_spacing").contains("12%"));
        // Zoom only ever shows percent.
        let zoom = help_of("zoom");
        assert!(!zoom.contains("1 is 100%"), "{zoom}");
        // Round 16 N3: a heading chip's help says its point once.
        let hs = meta::find("typography.heading_scale").unwrap();
        let chip = chip_help(hs, 2, defaults["typography"].get("heading_scale"));
        assert_eq!(chip, "H3, as a multiple of the text size. Default: 1.3x.");
    }

    /// Review 10 N3: the filter narrows rows by label, key and help.
    #[test]
    fn the_filter_matches_label_key_and_help() {
        let m = meta::SETTINGS
            .iter()
            .find(|m| m.path == "timing.message_seconds")
            .unwrap();
        assert!(matches(m, ""));
        assert!(matches(m, "message"));
        assert!(matches(m, "TIMING"));
        assert!(matches(m, "message_seconds"));
        assert!(matches(m, "time message"));
        assert!(!matches(m, "zoom"));
        let n = meta::SETTINGS.iter().filter(|m| matches(m, "zoom")).count();
        assert!((2..10).contains(&n), "{n}");
    }

    /// Review 10 N2: every number row says what it counts, in the main
    /// page's terms.
    #[test]
    fn every_number_has_a_unit() {
        for m in meta::SETTINGS {
            if m.range().is_some() || m.kind == Kind::Scale {
                assert!(unit(m.path).is_some(), "{} has no unit", m.path);
            }
        }
        assert_eq!(unit("base_size"), Some((1.0, " pt")));
        assert_eq!(unit("zoom"), Some((100.0, "%")));
        assert_eq!(unit("line_width"), Some((1.0, " characters")));
        assert_eq!(unit("tab_width"), Some((1.0, " spaces")));
        assert_eq!(unit("corner.hover_lift"), Some((100.0, "%")));
        assert_eq!(unit("timing.message_seconds"), Some((1.0, " s")));
    }

    /// Review 09 S3 (the field half): typing "Escape" must not bind "E" after
    /// the first letter; the list is stored when the field lets go.
    #[test]
    fn a_shortcut_is_stored_on_enter_not_per_keystroke() {
        let m = meta::SETTINGS
            .iter()
            .find(|m| m.path == "shortcuts.close_popup")
            .unwrap();
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin("Light");
        let mut v = json!([]);
        let field = Id::unique(("list-edit", m.path)).with("field");
        let frame = |events: Vec<egui::Event>, v: &mut Value| {
            let input = egui::RawInput {
                events,
                focused: true,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                list_edit(ui, &c, m, v, VALUE_W, &mut None);
            });
            full.textures_delta.clear();
        };
        frame(vec![], &mut v);
        ctx.memory_mut(|mem| mem.request_focus(field));
        frame(vec![], &mut v);
        frame(vec![egui::Event::Text("E".into())], &mut v);
        let typed = ctx.data(|d| d.get_temp::<String>(Id::unique(("list-edit", m.path))));
        assert_eq!(typed.as_deref(), Some("E"), "the field took the key");
        assert_eq!(v, json!([]), "stored while typing");
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        for t in ["s", "c", "a", "p", "e"] {
            frame(vec![egui::Event::Text(t.into())], &mut v);
        }
        frame(vec![enter], &mut v);
        frame(vec![], &mut v);
        assert_eq!(v, json!(["Escape"]));
    }

    /// Gate review: a field's caption ("Up to 3x") belongs to the field it
    /// describes, not to the row's label: since the finish review it sits
    /// beside the field, on its line, ending 8 pt short of it (R-Q14).
    #[test]
    fn a_range_caption_sits_beside_its_field() {
        let m = meta::SETTINGS
            .iter()
            .find(|m| m.path == "typography.body_line_height")
            .unwrap();
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin("Light");
        let mut v = json!(1.55);
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(320.0, 200.0),
                )),
                events,
                focused: true,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                setting(ui, &mut c, m, &mut v, Some(&json!(1.55)), &[]);
            });
            full.textures_delta.clear();
            fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
                match s {
                    egui::Shape::Text(t) => {
                        out.push((t.galley.text().to_owned(), t.visual_bounding_rect()))
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            let mut texts = Vec::new();
            full.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
            texts
        };
        frame(vec![]);
        frame(vec![tab]);
        frame(vec![]);
        frame(vec![egui::Event::Text("99".into())]);
        let texts = frame(vec![]);
        let field = ctx
            .memory(|m| m.focused())
            .and_then(|id| ctx.read_response(id));
        let field = field.expect("no focused field").rect;
        let (_, at) = texts
            .iter()
            .find(|(t, _)| t == "Up to 3x")
            .expect("no range caption");
        assert!(
            (field.left() - crate::style::S2 - at.right()).abs() <= 2.0
                && (at.center().y - field.center().y).abs() <= 2.0
                && at.left() > 100.0,
            "caption at {at:?} beside a field at {field:?}"
        );
    }

    /// Gate on R-Q14: a number's caption ("Up to 3x") moves no row: the
    /// row below an out-of-range field keeps its y.
    #[test]
    fn a_range_caption_moves_no_row() {
        let find = |p: &str| meta::SETTINGS.iter().find(|m| m.path == p).unwrap();
        let (m, below) = (
            find("typography.body_line_height"),
            find("layout.bottom_padding"),
        );
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin("Light");
        let mut v = json!(1.55);
        let mut w = json!(0.0);
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(320.0, 200.0),
                )),
                events,
                focused: true,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                ui.spacing_mut().item_spacing.y = crate::style::S1;
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                setting(ui, &mut c, m, &mut v, Some(&json!(1.55)), &[]);
                setting(ui, &mut c, below, &mut w, Some(&json!(0.0)), &[]);
            });
            full.textures_delta.clear();
            fn walk(s: &egui::Shape, label: &str, out: &mut Option<f32>) {
                match s {
                    egui::Shape::Text(t) if t.galley.text() == label => *out = Some(t.pos.y),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, label, out)),
                    _ => {}
                }
            }
            let mut y = None;
            full.shapes
                .iter()
                .for_each(|c| walk(&c.shape, below.label, &mut y));
            y.expect("no row below")
        };
        let still = frame(vec![]);
        frame(vec![tab]);
        frame(vec![]);
        frame(vec![egui::Event::Text("99".into())]);
        assert_eq!(frame(vec![]), still, "the row below moved");
    }

    /// Finish review 1: a caption ("Up to 400%", "Not a shortcut") stays in
    /// its own row's height, clear of its label, its field and every other
    /// text, so it never covers the next row's control (R-Q14).
    #[test]
    fn a_caption_never_covers_another_row() {
        let below = meta::SETTINGS
            .iter()
            .find(|m| m.path == "follow_os_text_scale")
            .unwrap();
        let mut bad = Vec::new();
        let rows = meta::SETTINGS
            .iter()
            .filter(|m| m.range().is_some() || m.kind == Kind::Chords);
        for m in rows {
            let typed: &[&str] = match m.range() {
                Some(_) => &["", "99999999", "-99999999"],
                None => &["Ctrl+Nope"],
            };
            for typed in typed {
                let ctx = egui::Context::default();
                let pal = crate::theme::builtin("Light");
                let mut v = match m.range() {
                    Some((lo, _)) => json!(lo),
                    None => json!(["Ctrl+O"]),
                };
                let mut w = json!(false);
                let tab = egui::Event::Key {
                    key: egui::Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                };
                let mut frame = |events: Vec<egui::Event>| {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(crate::settings_ui::WIDTH - 10.0, 200.0),
                        )),
                        events,
                        focused: true,
                        ..Default::default()
                    };
                    let mut full = ctx.run_ui(input, |ui| {
                        ui.spacing_mut().item_spacing.y = crate::style::S1;
                        let mut c = Ctx {
                            pal: &pal,
                            ring: false,
                            first: false,
                            stops: Default::default(),
                        };
                        let d = v.clone();
                        setting(ui, &mut c, m, &mut v, Some(&d), &[]);
                        setting(ui, &mut c, below, &mut w, Some(&json!(false)), &[]);
                    });
                    full.textures_delta.clear();
                    // Texts, and filled rects as "" (a cover over a label).
                    fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
                        match s {
                            egui::Shape::Text(t) => {
                                out.push((t.galley.text().to_owned(), t.visual_bounding_rect()))
                            }
                            egui::Shape::Rect(r) if r.fill.a() == 255 => {
                                out.push((String::new(), r.rect))
                            }
                            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                            _ => {}
                        }
                    }
                    let mut texts = Vec::new();
                    full.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
                    texts
                };
                frame(vec![]);
                frame(vec![tab.clone()]);
                frame(vec![]);
                // Past the "Automatic" switch to the number.
                if matches!(m.kind, Kind::OptNum(..)) {
                    frame(vec![tab.clone()]);
                    frame(vec![]);
                }
                if !typed.is_empty() {
                    frame(vec![egui::Event::Text((*typed).into())]);
                }
                let texts = frame(vec![]);
                let field = ctx
                    .memory(|m| m.focused())
                    .and_then(|id| ctx.read_response(id))
                    .map(|r| r.rect);
                let caption = texts.iter().find(|(t, _)| {
                    ["From ", "Up to ", "At least ", "Not a shortcut"]
                        .iter()
                        .any(|p| t.starts_with(p))
                });
                let Some((said, at)) = caption else {
                    bad.push(format!("{}: no caption for {typed:?}", m.path));
                    continue;
                };
                let next = texts.iter().find(|(t, _)| t == below.label).unwrap().1;
                let next_top = next.center().y - 12.0;
                // Words of its own row may be under it only if a cover,
                // painted after them, hides them whole.
                let covered = |i: usize, r: &egui::Rect| {
                    (texts[i + 1..].iter()).any(|(t, c)| t.is_empty() && c.contains_rect(*r))
                };
                let hits: Vec<&String> = (texts.iter().enumerate())
                    .filter(|(i, (t, r))| {
                        !t.is_empty() && t != said && r.intersects(*at) && !covered(*i, r)
                    })
                    .map(|(_, (t, _))| t)
                    .collect();
                if at.bottom() > next_top
                    || at.left() < 0.0
                    || !hits.is_empty()
                    || field.is_some_and(|f| f.intersects(*at))
                {
                    bad.push(format!(
                        "{}: {said:?} at {at:?}, next row from {next_top}, over {hits:?}",
                        m.path
                    ));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// Finish review 3: the H1 to H6 sizes are the shared value pill, as
    /// every other number on the page: a unit ("2x") and the value set to
    /// the pill's right, not a left-aligned bare "2" in a wider box.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "measures the Windows interface font; other systems draw a fallback"
    )]
    fn heading_sizes_are_value_pills() {
        let m = meta::SETTINGS
            .iter()
            .find(|m| m.kind == Kind::Scale)
            .unwrap();
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin("Light");
        crate::fonts::install(&ctx, None, None);
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let mut v = json!([2.0, 1.6, 1.3, 1.15, 1.0, 0.9]);
        let mut texts = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(crate::settings_ui::WIDTH - 10.0, 200.0),
                )),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                let d = v.clone();
                setting(ui, &mut c, m, &mut v, Some(&d), &[]);
            });
            full.textures_delta.clear();
            fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
                match s {
                    egui::Shape::Text(t) => {
                        out.push((t.galley.text().to_owned(), t.visual_bounding_rect()))
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            texts.clear();
            full.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        }
        let fields: Vec<egui::Rect> = ctx.viewport(|v| {
            let w = &v.prev_pass.widgets;
            (w.layers().flat_map(|(_, rs)| rs.iter()))
                .filter(|r| {
                    w.info(r.id)
                        .is_some_and(|i| i.role == egui::Role::SpinButton)
                })
                .map(|r| r.rect)
                .collect()
        });
        assert_eq!(fields.len(), 6, "fields: {fields:?}");
        assert!(
            fields.iter().all(|f| f.top() == fields[0].top()),
            "not on one line: {fields:?}"
        );
        assert!(
            fields.windows(2).all(|p| p[0].right() < p[1].left()),
            "pills touch: {fields:?}"
        );
        // Final review N1: one pill width and even gutters, "1.15x" too.
        let gaps: Vec<f32> = fields
            .windows(2)
            .map(|p| p[1].left() - p[0].right())
            .collect();
        assert!(
            (fields.iter()).all(|f| (f.width() - fields[0].width()).abs() <= 0.5)
                && gaps.iter().all(|g| (g - gaps[0]).abs() <= 0.5),
            "uneven pills: widths {:?}, gaps {gaps:?}",
            fields.iter().map(|f| f.width()).collect::<Vec<_>>()
        );
        let heads = ["H1", "H2", "H3", "H4", "H5", "H6"];
        for (want, h) in ["2", "1.6", "1.3", "1.15", "1", "0.9"]
            .into_iter()
            .zip(heads)
        {
            // The value, then its unit "x" as egui draws a suffix: right after it.
            let t = (texts.iter().filter(|(t, _)| t == want))
                .find_map(|(_, v)| {
                    (texts.iter())
                        .find(|(t, x)| t == "x" && (x.left() - v.right()).abs() <= 3.0)
                        .map(|(_, x)| v.union(*x))
                })
                .unwrap_or_else(|| panic!("no {want:?} with an \"x\" in {texts:?}"));
            let f = fields.iter().find(|f| f.contains_rect(t)).unwrap();
            assert!(
                f.right() - t.right() <= t.left() - f.left() + 1.0 && f.right() <= 302.0,
                "{want} at {t:?} is not set right in {f:?}"
            );
            // Round-10 review K1: the label ends where its value does.
            let l = (texts.iter().find(|(t, _)| t == h))
                .map(|(_, r)| *r)
                .unwrap_or_else(|| panic!("no {h} in {texts:?}"));
            assert!(
                (l.right() - t.right()).abs() <= 1.0,
                "{h} ends at {}, its value at {}",
                l.right(),
                t.right()
            );
        }
    }

    /// Final review G5: the H1 to H6 pills stop at the Reset column's
    /// leading edge, as every other control, not across Reset into the
    /// trailing inset.
    #[test]
    fn heading_sizes_stop_at_the_reset_column() {
        let m = meta::SETTINGS
            .iter()
            .find(|m| m.kind == Kind::Scale)
            .unwrap();
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin("Light");
        crate::fonts::install(&ctx, None, None);
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let mut v = json!([2.0, 1.6, 1.3, 1.15, 1.0, 0.9]);
        let mut reset = egui::Rect::NOTHING;
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(700.0, 200.0),
                )),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                // A changed value, so Reset shows.
                let d = json!([2.0, 1.6, 1.3, 1.15, 1.0, 1.0]);
                setting(ui, &mut c, m, &mut v, Some(&d), &[]);
            });
            full.textures_delta.clear();
            fn walk(s: &egui::Shape, out: &mut egui::Rect) {
                match s {
                    egui::Shape::Text(t) if t.galley.text() == "Reset" => {
                        *out = t.visual_bounding_rect()
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            full.shapes.iter().for_each(|c| walk(&c.shape, &mut reset));
        }
        assert!(reset.is_positive(), "no Reset drawn");

        let right = ctx.viewport(|v| {
            let w = &v.prev_pass.widgets;
            (w.layers().flat_map(|(_, rs)| rs.iter()))
                .filter(|r| {
                    w.info(r.id)
                        .is_some_and(|i| i.role == egui::Role::SpinButton)
                })
                .map(|r| r.rect.right())
                .fold(0.0, f32::max)
        });
        assert!(
            right < reset.left(),
            "the H6 pill ends at {right}, past Reset at {}",
            reset.left()
        );
    }

    /// Gate review: while a number being typed is out of range, its field
    /// shows one ring, the danger outline, in place of the focus ring.
    #[test]
    fn an_out_of_range_number_shows_one_ring() {
        let m = meta::SETTINGS
            .iter()
            .find(|m| m.path == "typography.body_line_height")
            .unwrap();
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin("Light");
        ctx.global_style_mut(|st| st.visuals = crate::theme::visuals(&pal, &Default::default()));
        let mut v = json!(1.55);
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                focused: true,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: true,
                    first: false,
                    stops: Default::default(),
                };
                setting(ui, &mut c, m, &mut v, Some(&json!(1.55)), &[]);
            });
            full.textures_delta.clear();
            fn walk(s: &egui::Shape, out: &mut Vec<egui::Color32>) {
                match s {
                    egui::Shape::Rect(r) if r.stroke.width > 0.0 => out.push(r.stroke.color),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            let mut strokes = Vec::new();
            full.shapes
                .iter()
                .for_each(|c| walk(&c.shape, &mut strokes));
            strokes
        };
        frame(vec![]);
        frame(vec![tab]);
        frame(vec![]);
        frame(vec![egui::Event::Text("99".into())]);
        let strokes = frame(vec![]);
        let focus = crate::style::focus_stroke(&pal).color;
        assert!(
            strokes.contains(&pal.danger.0),
            "no danger outline: {strokes:?}"
        );
        assert!(
            !strokes.contains(&focus),
            "the focus ring stays too: {strokes:?}"
        );
        // Nor the field's own focus stroke (the selection stroke, in ink).
        let edit = ctx.global_style().visuals.selection.stroke.color;
        assert!(
            !strokes.contains(&edit),
            "the field's stroke stays: {strokes:?}"
        );
    }

    /// Drive N9 and S7: a number typed out of its range is not applied: the
    /// row says the range it broke, in the danger colour, and Enter leaves
    /// the stored value as it was rather than clamping it unseen.
    #[test]
    fn a_number_out_of_range_says_so_and_is_not_applied() {
        let m = meta::SETTINGS
            .iter()
            .find(|m| m.path == "typography.body_line_height")
            .unwrap();
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin("Light");
        let mut v = json!(1.55);
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let frame = |events: Vec<egui::Event>, v: &mut Value| {
            let input = egui::RawInput {
                events,
                focused: true,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                setting(ui, &mut c, m, v, Some(&json!(1.55)), &[]);
            });
            full.textures_delta.clear();
            let said: Vec<(String, egui::Color32)> = (full.shapes.iter())
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.fallback_color)),
                    _ => None,
                })
                .collect();
            said
        };
        frame(vec![], &mut v);
        frame(vec![key(egui::Key::Tab)], &mut v);
        frame(vec![], &mut v);
        let said = frame(vec![egui::Event::Text("99".into())], &mut v);
        let said = [said, frame(vec![], &mut v)].concat();
        assert_eq!(v, json!(1.55), "99 was applied while typed");
        assert!(
            said.iter().any(|(t, _)| t == "Up to 3x"),
            "the range is not said: {said:?}"
        );
        frame(vec![key(egui::Key::Enter)], &mut v);
        frame(vec![], &mut v);
        assert_eq!(v, json!(1.55), "Enter clamped 99 unseen");
    }

    /// Round 16 S2: switching Word spacing's "Follow text spacing" off keeps
    /// the spacing the page was using (letters x 4/3), not the range's top,
    /// and the row's label stays on one line with the number showing.
    #[test]
    fn word_spacing_off_follow_keeps_the_followed_value() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings::default();
        s.typography.letter_spacing = 0.12;
        let before = s.typography.word_space();
        let frame = |events: Vec<egui::Event>, s: &mut Settings| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 40_000.0),
                )),
                events,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                ui.set_width(crate::settings_ui::WIDTH);
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                page(ui, &mut c, s, &mut Page::All);
            });
            full.textures_delta.clear();
            full.shapes
        };
        frame(vec![], &mut s);
        let words = ctx
            .data(|d| d.get_temp::<egui::Rect>(Id::unique(("words", "typography.word_spacing"))))
            .expect("no switch words");
        let at = pos2(words.right() + 24.0, words.center().y);
        let b = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(at), b(true)], &mut s);
        frame(vec![b(false)], &mut s);
        frame(vec![], &mut s);
        let w = s.typography.word_spacing.expect("the switch stayed on");
        assert!(
            (w - before).abs() < 1e-4,
            "word spacing jumped from {before} to {w}"
        );
        let shapes = frame(vec![], &mut s);
        let mut rows = None;
        fn find(s: &egui::Shape, rows: &mut Option<usize>) {
            match s {
                egui::Shape::Text(t) if t.galley.text() == "Word spacing" => {
                    *rows = Some(t.galley.rows.len())
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| find(s, rows)),
                _ => {}
            }
        }
        shapes.iter().for_each(|c| find(&c.shape, &mut rows));
        assert_eq!(rows, Some(1), "the Word spacing label wraps");
    }

    /// Round 17 N2: at the popup's width no row label of All settings wraps
    /// ("Markers in Read" broke beside its two choices).
    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "measures the Windows interface font; other systems draw a fallback"
    )]
    fn no_all_settings_label_wraps() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings::default();
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 40_000.0),
                )),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                ui.set_width(crate::settings_ui::WIDTH);
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                page(ui, &mut c, &mut s, &mut Page::All);
            });
            full.textures_delta.clear();
            shapes = full.shapes;
        }
        fn find(s: &egui::Shape, out: &mut Vec<(String, usize)>) {
            match s {
                egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.galley.rows.len())),
                egui::Shape::Vec(v) => v.iter().for_each(|s| find(s, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        shapes.iter().for_each(|c| find(&c.shape, &mut texts));
        let wrapped: Vec<&str> = (meta::SETTINGS.iter())
            .filter(|m| texts.iter().any(|(t, n)| t == m.label && *n > 1))
            .map(|m| m.label)
            .collect();
        assert!(wrapped.is_empty(), "labels wrap: {wrapped:?}");
    }

    /// R-M1: "Every setting in ez-md" stays true: each entry of the settings
    /// table is named on the page, and so is the subtitle.
    #[test]
    fn every_setting_appears_on_the_page() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 40_000.0),
            )),
            ..Default::default()
        };
        let mut full = ctx.run_ui(input, |ui| {
            let mut c = Ctx {
                pal: &pal,
                ring: false,
                first: false,
                stops: Default::default(),
            };
            page(ui, &mut c, &mut s, &mut Page::All);
        });
        full.textures_delta.clear();
        fn texts(shape: &egui::Shape, out: &mut String) {
            match shape {
                egui::Shape::Text(t) => {
                    out.push_str(t.galley.text());
                    out.push('\n');
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let mut drawn = String::new();
        for c in &full.shapes {
            texts(&c.shape, &mut drawn);
        }
        assert!(drawn.contains("All settings"), "no title");
        assert!(
            drawn.contains("Every setting in ez-md, grouped. Changed ones are marked."),
            "no subtitle"
        );
        for m in meta::SETTINGS {
            let named = match m.kind {
                Kind::Colors => "Colors over the theme",
                _ => m.label,
            };
            assert!(
                drawn.lines().any(|l| l == named),
                "{} ({named}) not on the page",
                m.path
            );
        }
    }

    /// R-T2: in the popup's footer the question groups with "Ask your agent",
    /// S2 further from "All settings" above it than from its answer.
    #[test]
    fn the_footer_question_groups_with_its_answer() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut full = ctx.run_ui(Default::default(), |ui| {
            let mut c = Ctx {
                pal: &pal,
                ring: false,
                first: false,
                stops: Default::default(),
            };
            footer(ui, &mut c, &mut Page::Main, false);
        });
        full.textures_delta.clear();
        let y = |want: &str| {
            fn walk(shape: &egui::Shape, want: &str) -> Option<f32> {
                match shape {
                    egui::Shape::Text(t) if t.galley.text() == want => Some(t.pos.y),
                    egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, want)),
                    _ => None,
                }
            }
            (full.shapes.iter())
                .find_map(|c| walk(&c.shape, want))
                .unwrap_or_else(|| panic!("no {want}"))
        };
        let (all, ask) = (y("All settings"), y("Ask your agent"));
        let want = y("Want the advanced configuration?");
        assert!(
            want - all >= ask - want + crate::style::S2,
            "All settings {all}, question {want}, Ask your agent {ask}"
        );
    }

    /// R-T2: turning the shadow on over a theme whose own shadow is "none"
    /// writes the built-in shade; removing the override would change nothing.
    #[test]
    fn the_shadow_switch_turns_on_over_a_flat_theme() {
        use crate::theme::{SHADE_LIGHT, Shade};
        let light = serde_json::to_value(SHADE_LIGHT).ok();
        assert_eq!(shadow_switch(true, true, Some(Shade::NONE), false), light);
        assert_eq!(shadow_switch(true, false, Some(Shade::NONE), false), light);
        assert_eq!(shadow_switch(true, true, Some(SHADE_LIGHT), false), None);
        assert_eq!(
            shadow_switch(false, false, Some(SHADE_LIGHT), false),
            Some("none".into())
        );
    }

    /// A changed row's Reset sits beside its value without moving it: the
    /// Theme dropdown's text starts where the font fields' text does (the
    /// R-T2 gate's note).
    #[test]
    fn a_changed_value_keeps_the_value_column() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings {
            theme: "Dracula".into(),
            ..Settings::default()
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 40_000.0),
            )),
            ..Default::default()
        };
        let mut full = ctx.run_ui(input, |ui| {
            let mut c = Ctx {
                pal: &pal,
                ring: false,
                first: false,
                stops: Default::default(),
            };
            page(ui, &mut c, &mut s, &mut Page::All);
        });
        full.textures_delta.clear();
        fn find(shape: &egui::Shape, word: &str, out: &mut Vec<f32>) {
            match shape {
                egui::Shape::Text(t) if t.galley.text() == word => out.push(t.pos.x),
                egui::Shape::Vec(v) => v.iter().for_each(|s| find(s, word, out)),
                _ => {}
            }
        }
        let (mut theme, mut font) = (Vec::new(), Vec::new());
        for c in &full.shapes {
            find(&c.shape, "Dracula", &mut theme);
            find(&c.shape, "Automatic", &mut font);
        }
        let (t, f) = (theme[0], font[0]);
        assert!((t - f).abs() < 2.0, "Theme value at {t}, font field at {f}");
    }

    /// Drive N2: a notice that wraps keeps one left edge, the rows' column,
    /// and does not run back to the page's edge.
    #[test]
    fn a_wrapped_notice_keeps_the_row_column() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let info = crate::config::runtime::Info {
            notices: vec![
                "settings.json: \"zoom\" needs a number from 0.5 to 4; \"huge\" was ignored; kept in the file as written".into(),
            ],
            ..Default::default()
        };
        ctx.data_mut(|d| {
            d.insert_temp(crate::config::runtime::info_id(), std::sync::Arc::new(info))
        });
        let pal = crate::theme::builtin("Light");
        let mut s = Settings::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 40_000.0),
            )),
            ..Default::default()
        };
        let mut full = ctx.run_ui(input, |ui| {
            let mut c = Ctx {
                pal: &pal,
                ring: false,
                first: false,
                stops: Default::default(),
            };
            rows(ui, &mut c, &mut s, "");
        });
        full.textures_delta.clear();
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, f32)>) {
            match shape {
                egui::Shape::Text(t) => {
                    for row in &t.galley.rows {
                        out.push((t.galley.text().to_owned(), t.pos.x + row.rect().min.x));
                    }
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        full.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        let col = texts.iter().find(|(t, _)| t == "Profile").unwrap().1;
        let lines: Vec<f32> = texts
            .iter()
            .filter(|(t, _)| t.contains("huge"))
            .map(|(_, x)| *x)
            .collect();
        assert!(lines.len() > 1, "the notice should wrap at 300 px");
        for x in lines {
            assert!((x - col).abs() < 1.0, "notice line at {x}, rows at {col}");
        }
    }

    /// R-T2: All settings rows sit on a 28 px pitch (a 24 px row and S1).
    #[test]
    fn all_settings_rows_keep_a_28_pitch() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 40_000.0),
            )),
            ..Default::default()
        };
        let mut full = ctx.run_ui(input, |ui| {
            let mut c = Ctx {
                pal: &pal,
                ring: false,
                first: false,
                stops: Default::default(),
            };
            page(ui, &mut c, &mut s, &mut Page::All);
        });
        full.textures_delta.clear();
        let labels: Vec<&str> = meta::SETTINGS.iter().map(|m| m.label).collect();
        fn walk(shape: &egui::Shape, labels: &[&str], out: &mut Vec<f32>) {
            match shape {
                egui::Shape::Text(t) if labels.contains(&t.galley.text()) => out.push(t.pos.y),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, labels, out)),
                _ => {}
            }
        }
        let mut ys = Vec::new();
        full.shapes
            .iter()
            .for_each(|c| walk(&c.shape, &labels, &mut ys));
        ys.sort_by(f32::total_cmp);
        let mut pitches: Vec<i32> = ys
            .windows(2)
            .map(|w| (w[1] - w[0]).round() as i32)
            .collect();
        pitches.sort();
        // The most common step between rows is the pitch; sections add space.
        let pitch = pitches
            .chunk_by(|a, b| a == b)
            .max_by_key(|c| c.len())
            .map(|c| c[0]);
        assert_eq!(pitch, Some(28), "{pitches:?}");
    }

    /// Drive S5: the Profile field is a focus stop and shows the ring, as the
    /// font fields do.
    #[test]
    fn the_profile_field_shows_the_focus_ring() {
        let pal = crate::theme::builtin("Light");
        let stop = std::cell::Cell::new(None);
        let draw = |ui: &mut Ui| {
            let mut c = Ctx {
                pal: &pal,
                ring: true,
                first: false,
                stops: Default::default(),
            };
            profile_row(ui, &mut c, &mut Settings::default(), false);
            stop.set(c.stops.get().0);
        };
        let mut draw = draw;
        crate::style::tests::accent_strokes(None, &mut draw);
        let id = stop.get().expect("the Profile field is no focus stop");
        let strokes = crate::style::tests::accent_strokes(Some(id), draw);
        assert_eq!(strokes.len(), 1, "{strokes:?}");
    }

    /// The page ends with the running version and a link to the releases,
    /// so a newer build is one click away without the app going online.
    #[test]
    fn page_ends_with_version_and_releases_link() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let drawn = all_page_texts(&ctx, &mut Settings::default(), 2, |_| {});
        let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
        assert!(drawn.contains(&version), "{drawn:?}");
        assert!(
            drawn.iter().any(|t| t == "See releases on GitHub"),
            "{drawn:?}"
        );
        assert_eq!(RELEASES_URL, "https://github.com/jameskrape/ez-md/releases");
    }

    /// All text the All settings page draws on its `n`th frame, with
    /// `before` run on the context ahead of each frame.
    fn all_page_texts(
        ctx: &egui::Context,
        s: &mut Settings,
        n: usize,
        before: impl Fn(&egui::Context),
    ) -> Vec<String> {
        let pal = crate::theme::builtin("Light");
        let mut drawn = Vec::new();
        for _ in 0..n {
            before(ctx);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 40_000.0),
                )),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                page(ui, &mut c, s, &mut Page::All);
            });
            full.textures_delta.clear();
            fn texts(shape: &egui::Shape, out: &mut Vec<String>) {
                match shape {
                    egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                    _ => {}
                }
            }
            drawn.clear();
            full.shapes.iter().for_each(|c| texts(&c.shape, &mut drawn));
        }
        drawn
    }

    /// Drive V10: no spacing value reads "0x text size" (zero is "Normal",
    /// as in the popup), and a shortcut field is as wide as its value.
    #[test]
    fn values_read_plainly_and_fit_their_fields() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings::default();
        s.typography.letter_spacing = 0.0;
        let mut shapes = Vec::new();
        for _ in 0..4 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 40_000.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                page(ui, &mut c, &mut s, &mut Page::All);
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let texts: Vec<(String, egui::Rect, egui::Rect)> = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                    c.clip_rect,
                )),
                _ => None,
            })
            .collect();
        // The number and its unit draw apart: "0" right before "x text size".
        let zero_x = texts.iter().any(|(z, a, _)| {
            z == "0"
                && texts.iter().any(|(u, b, _)| {
                    u == "x text size"
                        && (a.center().y - b.center().y).abs() < 3.0
                        && (b.left() - a.right()).abs() < 4.0
                })
        });
        assert!(!zero_x, "a value reads 0x text size");
        let (_, r, clip) = texts
            .iter()
            .find(|(t, _, _)| t == "Ctrl+Equals, Ctrl+Plus")
            .expect("no Zoom in value");
        assert!(
            r.right() <= clip.right(),
            "Zoom in's value {r:?} is cut at {clip:?}"
        );
    }

    /// Drive V6 (R3-13): Reset is a Tab stop after its own control, and
    /// pressing it hands the focus to that control instead of dropping it.
    #[test]
    fn reset_follows_its_control_and_gives_it_the_focus() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings {
            follow_os_text_scale: false,
            ..Settings::default()
        };
        let run = |s: &mut Settings, key: Option<egui::Key>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 40_000.0),
                )),
                events: key
                    .map(|key| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })
                    .into_iter()
                    .collect(),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                page(ui, &mut c, s, &mut Page::All);
            });
            out.textures_delta.clear();
            out.shapes
        };
        let shapes = run(&mut s, None);
        let reset = shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == "Reset" => {
                    Some(t.galley.rect.translate(t.pos.to_vec2()).center())
                }
                _ => None,
            })
            .expect("no Reset");
        let rect = |id| ctx.read_response(id).map(|r| r.rect);
        let mut before = None;
        for _ in 0..400 {
            let was = ctx.memory(|m| m.focused());
            run(&mut s, Some(egui::Key::Tab));
            let now = ctx.memory(|m| m.focused()).and_then(rect);
            if now.is_some_and(|r| r.contains(reset)) {
                before = was.and_then(rect);
                break;
            }
        }
        let before = before.expect("Tab never reached Reset");
        assert!(
            (before.center().y - reset.y).abs() < 6.0 && before.right() < reset.x,
            "the stop before Reset is {before:?}, not its control"
        );
        run(&mut s, Some(egui::Key::Enter));
        run(&mut s, None);
        assert!(s.follow_os_text_scale, "Reset did nothing");
        let f = ctx.memory(|m| m.focused()).and_then(rect);
        assert!(
            f.is_some_and(|r| (r.center().y - reset.y).abs() < 6.0),
            "after Reset the focus is on {f:?}"
        );
    }

    /// Drive S11a: choosing a profile shows its caption in a slot that is
    /// always kept, so the rows below keep their place.
    #[test]
    fn rows_keep_their_place_when_a_profile_is_chosen() {
        let ys = |profile: Option<&str>| {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            let pal = crate::theme::builtin("Light");
            let mut s = Settings {
                profile: profile.map(str::to_owned),
                ..Settings::default()
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 40_000.0),
                )),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                page(ui, &mut c, &mut s, &mut Page::All);
            });
            full.textures_delta.clear();
            let labels: Vec<&str> = meta::SETTINGS.iter().map(|m| m.label).collect();
            fn walk(shape: &egui::Shape, labels: &[&str], out: &mut Vec<(String, f32)>) {
                match shape {
                    egui::Shape::Text(t) if labels.contains(&t.galley.text()) => {
                        out.push((t.galley.text().to_owned(), t.pos.y))
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, labels, out)),
                    _ => {}
                }
            }
            let mut out = Vec::new();
            full.shapes
                .iter()
                .for_each(|c| walk(&c.shape, &labels, &mut out));
            out
        };
        let none = ys(None);
        let mine = ys(Some("Mine"));
        assert!(none.len() > 5, "{none:?}");
        assert_eq!(none[..5], mine[..5], "rows moved under a profile");
    }

    /// Finish review nit: with no profile, the kept caption slot is one
    /// 12 pt line, not a control-height row (it left about 36 px of empty
    /// space before "Look").
    #[test]
    fn the_profile_slot_is_one_caption_line() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings::default();
        let mut slot = 0.0;
        let mut line = 0.0;
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 400.0),
                )),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                ui.spacing_mut().item_spacing.y = crate::style::S1;
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                let top = ui.cursor().top();
                let r = row(ui, &c, "Row", |_| {});
                let row_h = r.rect.height();
                profile_row(ui, &mut c, &mut s, false);
                // Two rows, then the slot, each with its spacing.
                slot = ui.cursor().top() - top - 2.0 * row_h - 3.0 * crate::style::S1;
                line = ui.fonts_mut(|f| f.row_height(&FontId::proportional(12.0)));
            });
            full.textures_delta.clear();
        }
        assert!(slot <= line + 0.5, "slot {slot}, a line {line}");
    }

    /// Drive S11b: a changed row keeps its control's width; every row keeps
    /// the Reset slot, so no field narrows under the pointer.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn a_changed_row_keeps_its_fields_width() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let mut s = Settings::default();
        s.files.open_extensions = vec!["md".into()];
        let drawn = all_page_texts(&ctx, &mut s, 2, |_| {});
        assert!(drawn.iter().any(|t| t == "Reset"), "the row is not changed");
        let fields: Vec<egui::Rect> = ctx.viewport(|v| {
            let w = &v.prev_pass.widgets;
            (w.layers().flat_map(|(_, rs)| rs.iter()))
                .filter(|r| {
                    w.info(r.id)
                        .is_some_and(|i| i.role == egui::Role::TextInput)
                })
                .map(|r| r.rect)
                .collect()
        });
        // The first is the search field; the rest are value fields.
        let rights: Vec<f32> = fields[1..].iter().map(|r| r.right().round()).collect();
        assert!(rights.len() > 2, "fields: {rights:?}");
        assert!(
            rights.windows(2).all(|p| p[0] == p[1]),
            "right edges {rights:?}"
        );
    }

    /// Drive S7: a shortcut that does not parse stays in its field after it
    /// lets go, with a line saying what is wrong; a number being typed says
    /// its range.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn bad_input_says_what_is_wrong() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut s = Settings::default();
        let id = Id::unique(("list-edit", "shortcuts.save"));
        let typed = |ctx: &egui::Context| {
            if ctx.cumulative_pass_nr() == 0 {
                ctx.data_mut(|d| d.insert_temp(id, "Ctrl+Banana".to_owned()));
            }
        };
        let drawn = all_page_texts(&ctx, &mut s, 3, typed);
        assert!(
            drawn.iter().any(|t| t == "Ctrl+Banana"),
            "the typing was dropped"
        );
        assert!(
            drawn.iter().any(|t| t == "Not a shortcut: Ctrl+Banana"),
            "no word of what is wrong"
        );
        assert_eq!(
            s.shortcuts.table().len(),
            Settings::default().shortcuts.table().len()
        );

        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        all_page_texts(&ctx, &mut s, 1, |_| {});
        let first_number = ctx.viewport(|v| {
            let w = &v.prev_pass.widgets;
            (w.layers().flat_map(|(_, rs)| rs.iter()))
                .find(|r| {
                    w.info(r.id)
                        .is_some_and(|i| i.role == egui::Role::SpinButton)
                })
                .map(|r| r.id)
        });
        let first_number = first_number.expect("no number on the page");
        ctx.memory_mut(|m| m.request_focus(first_number));
        let drawn = all_page_texts(&ctx, &mut s, 2, |_| {});
        assert!(
            drawn
                .iter()
                .any(|t| t.starts_with("From ") && t.contains(" to ")),
            "no range while typing"
        );
    }

    /// Drive S13, a11y AE-12 and AE-17: choices read as words in the main
    /// page's capitals, never as stored values, and the word spacing switch
    /// says what it follows.
    #[test]
    fn choices_and_switches_read_as_words() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 40_000.0),
            )),
            ..Default::default()
        };
        let mut full = ctx.run_ui(input, |ui| {
            let mut c = Ctx {
                pal: &pal,
                ring: false,
                first: false,
                stops: Default::default(),
            };
            page(ui, &mut c, &mut s, &mut Page::All);
        });
        full.textures_delta.clear();
        fn texts(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let mut drawn = Vec::new();
        full.shapes.iter().for_each(|c| texts(&c.shape, &mut drawn));
        for word in [
            "System",
            "On",
            "Off",
            "Serif",
            "Sans",
            "Hidden",
            "Never",
            "With the caret",
        ] {
            assert!(drawn.iter().any(|t| t == word), "no {word}");
        }
        for raw in ["system", "serif", "hidden", "caret_block", "Match the bar"] {
            assert!(!drawn.iter().any(|t| t == raw), "{raw} drawn");
        }
        assert!(drawn.iter().any(|t| t == "Follow text spacing"));
    }

    /// R-T2: the filter field shows the one accent focus stroke.
    #[test]
    fn the_filter_field_paints_one_accent_stroke() {
        let pal = crate::theme::builtin("Light");
        let id = Id::unique("more-filter").with("field");
        let strokes = crate::style::tests::accent_strokes(Some(id), |ui| {
            let mut c = Ctx {
                pal: &pal,
                ring: false,
                first: false,
                stops: Default::default(),
            };
            let mut s = Settings::default();
            page(ui, &mut c, &mut s, &mut Page::All);
        });
        assert_eq!(strokes.len(), 1, "{strokes:?}");
        assert_eq!(strokes[0].corner_radius, crate::style::CONTROL.into());
    }

    /// Final review F3: in All settings, Profile's field stops on the value
    /// column as every other row's does (before the Reset column), and the
    /// break before "Look" is the one every group break uses.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn profile_sits_on_the_value_column_and_the_group_rhythm() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let pal = crate::theme::builtin("Light");
        let mut s = Settings::default();
        let mut texts = Vec::new();
        // Two frames: a row lays its label out in the room the control left.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 40_000.0),
                )),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let mut c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                page(ui, &mut c, &mut s, &mut Page::All);
            });
            full.textures_delta.clear();
            fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
                match shape {
                    egui::Shape::Text(t) => {
                        out.push((t.galley.text().to_owned(), t.visual_bounding_rect()))
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            texts.clear();
            full.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        }
        // The first drop-down is Profile's, the second Theme's.
        let combos: Vec<egui::Rect> = ctx.viewport(|v| {
            let w = &v.prev_pass.widgets;
            (w.layers().flat_map(|(_, rs)| rs.iter()))
                .filter(|r| w.info(r.id).is_some_and(|i| i.role == egui::Role::ComboBox))
                .map(|r| r.rect)
                .collect()
        });
        assert!(combos.len() > 1, "{combos:?}");
        assert_eq!(
            (combos[0].left().round(), combos[0].right().round()),
            (combos[1].left().round(), combos[1].right().round()),
            "Profile's field against Theme's"
        );
        let at = |want: &str| {
            texts
                .iter()
                .find(|(t, _)| t == want)
                .unwrap_or_else(|| panic!("no {want}"))
                .1
        };
        // R-Q26: with no profile the caption says where changes go, and the
        // break after it is every group's break.
        // Measured as ink: the last line's foot to the next heading's top.
        let profile_gap = at("Look").top() - at(NO_PROFILE).bottom();
        // A row's foot is its value control's, the box around "4".
        let four = at("4").center();
        let row_foot = ctx.viewport(|v| {
            let w = &v.prev_pass.widgets;
            (w.layers().flat_map(|(_, rs)| rs.iter()))
                .filter(|r| r.rect.contains(four) && r.rect.height() < 40.0)
                .map(|r| r.rect.bottom())
                .fold(f32::MIN, f32::max)
        });
        let group_gap = at("Type").top() - row_foot;

        // Glyph ink is not a box, so a pixel either way is the same break.
        assert!(
            (profile_gap - group_gap).abs() <= 2.0,
            "caption to Look {profile_gap}, Control corners to Type {group_gap}"
        );
    }
}
