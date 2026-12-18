//! The in-app questions that guard files: a modal for decisions that block (save,
//! overwrite, recovered work) and a quiet strip above the document for a file
//! that changed or vanished on disk (R-F4).

use crate::doc::Document;
use crate::theme::Palette;
use eframe::egui::{self, Id, RichText};

/// The close question's buttons and its default, in Apple's alert order: the
/// default trailing (drive E13). A destructive answer is never the default,
/// so never filled (ruling A3).
pub const UNSAVED: (&[&str], usize) = (&["Don't save", "Cancel", "Save"], 2);
/// The overwrite question's buttons; Cancel stays its default (ruling A3).
pub const OVERWRITE: (&[&str], usize) = (&["Overwrite", "Cancel"], 1);
/// The recovered-work question's buttons and its default.
pub const RECOVERED: (&[&str], usize) = (&["Restore all", "Discard"], 0);

/// A modal question with a row of buttons; returns the index of the one clicked.
/// `focus` is the default: it takes the keyboard first, and Enter presses it
/// whatever has focus, as in Apple's alerts (R-Q22); Space presses the focused.
pub fn ask(
    ctx: &egui::Context,
    pal: &Palette,
    id: &str,
    question: &str,
    detail: Option<&str>,
    buttons: &[&str],
    focus: usize,
) -> Option<usize> {
    let mut answer = None;
    egui::Modal::new(Id::unique(("prompt", id)))
        .frame(frame(&ctx.global_style()))
        .backdrop_color(crate::style::MODAL_BACKDROP)
        .show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(RichText::new(question).size(16.0).color(pal.ink.0));
            if let Some(d) = detail {
                ui.add_space(4.0);
                ui.label(RichText::new(d).size(13.0).color(pal.muted.0));
            }
            ui.add_space(12.0);
            // On the trailing edge (drive N6), added in reading order so Tab
            // walks them as seen (drive a11y R3-2): measured, then pushed over.
            let apart = buttons.len() == 3;
            let pad = 2.0 * ui.spacing().button_padding.x + 4.0;
            let font = egui::FontId::proportional(13.0);
            let mut row: f32 = (buttons.iter())
                .map(|l| {
                    let t = ui.fonts_mut(|f| {
                        f.layout_no_wrap((*l).to_owned(), font.clone(), egui::Color32::WHITE)
                    });
                    t.size().x + pad
                })
                .sum();
            row += ui.spacing().item_spacing.x * (buttons.len().saturating_sub(1)) as f32;
            if apart {
                row += crate::style::S6;
            }
            let ltr = egui::Layout::left_to_right(egui::Align::Center);
            // Taken before any button sees it, so a focused Don't save never
            // answers to Enter (R-Q22).
            let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            ui.with_layout(ltr, |ui| {
                ui.add_space((ui.available_width() - row).max(0.0));
                // The default is drawn as the default whatever has focus; of
                // three, the first stands apart from the two that keep the
                // work, as in Apple's alerts (drive E13).
                let mut shown = Vec::new();
                for (i, l) in buttons.iter().enumerate() {
                    if i == 1 && apart {
                        ui.add_space(crate::style::S6);
                    }
                    shown.push(if i == focus {
                        crate::style::dialog_default(ui, l, pal)
                    } else {
                        crate::style::button(ui, l, false)
                    });
                }
                // Focus anywhere but these buttons (the editor, say) moves to
                // the default one, so Enter answers and never types (review 04 S13).
                let focused = ui.memory(|m| m.focused());
                if !shown.iter().any(|b| Some(b.id) == focused)
                    && let Some(b) = shown.get(focus)
                {
                    b.request_focus();
                }
                answer = (enter && focus < shown.len())
                    .then_some(focus)
                    .or_else(|| shown.iter().position(|b| b.clicked()));
            });
        });
    answer
}

/// A dialog: the shared panel, text 16 px in (R-O1 rule 5).
fn frame(style: &egui::Style) -> egui::Frame {
    crate::style::panel_frame(style, crate::style::Touch::None)
        .inner_margin(crate::style::PAD_DIALOG)
}

/// What the disk strip asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskChoice {
    Reload,
    KeepMine,
    UndoReload,
}

/// One muted line above the document when its file changed under unsaved edits
/// (with Reload and Keep mine) or was deleted on disk.
pub fn disk_strip(ui: &mut egui::Ui, doc: &Document, pal: &Palette) -> Option<DiskChoice> {
    if !doc.conflict && !doc.missing && !doc.can_undo_reload() {
        return None;
    }
    let mut choice = None;
    let name = doc.title();
    ui.add_space(crate::style::S2);
    let row = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 20.0), row, |ui| {
        // Off the window edge, on the 4 pt steps (drive AE-9).
        ui.add_space(crate::style::S3);
        let link = |ui: &mut egui::Ui, text: &str, tip: &str| {
            ui.add(
                egui::Button::new(RichText::new(text).size(13.0).color(pal.accent.0)).frame(false),
            )
            .on_hover_text(tip)
            .clicked()
        };
        let muted = |t: String| RichText::new(t).size(13.0).color(pal.muted.0);
        if doc.can_undo_reload() && !doc.conflict && !doc.missing {
            ui.label(muted(format!("Reloaded {name} from disk.")));
            if link(ui, "Undo", "Put your edits back") {
                choice = Some(DiskChoice::UndoReload);
            }
        } else if doc.missing {
            ui.label(muted(format!(
                "{name} was deleted on disk. Save to keep it."
            )));
        } else {
            ui.label(muted(format!("{name} changed on disk.")));
            if link(ui, "Reload", "Load the file from disk; your edits are lost") {
                choice = Some(DiskChoice::Reload);
            }
            if link(ui, "Keep mine", "Keep your edits; saving replaces the file") {
                choice = Some(DiskChoice::KeepMine);
            }
        }
    });
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review 04 S13: a question takes the keyboard from the editor, so Enter
    /// answers it instead of typing a line into the document.
    #[test]
    fn enter_under_a_question_answers_it_and_types_nothing() {
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin("Light");
        let mut text = String::from("abc");
        let field = Id::unique("editor");
        let mut answer = None;
        let mut frame = |ctx: &egui::Context, events: Vec<egui::Event>, asking: bool| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                ui.add(egui::TextEdit::multiline(&mut text).id(field));
                let ctx = ui.ctx().clone();
                if asking {
                    answer = answer.or(ask(&ctx, &pal, "t", "Save?", None, &["Save", "Cancel"], 0));
                }
            });
            out.textures_delta.clear();
        };
        frame(&ctx, vec![], false);
        ctx.memory_mut(|m| m.request_focus(field));
        frame(&ctx, vec![], false);
        frame(&ctx, vec![], true);
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, vec![enter], true);
        frame(&ctx, vec![], true);
        assert_eq!(text, "abc", "Enter typed into the document");
        assert_eq!(answer, Some(0), "Enter did not press the default button");
    }

    /// Draws the question for a few frames and returns the dialog's frame shape.
    pub(crate) fn dialog_frame() -> egui::epaint::RectShape {
        let pal = crate::theme::builtin("Light");
        let ctx = crate::style::tests::still_ctx(&pal);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                ask(ui.ctx(), &pal, "t", "Save?", None, &["Save", "Cancel"], 0);
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        crate::style::tests::rects(&shapes)
            .into_iter()
            .find(|r| r.fill == pal.bar.0)
            .expect("no dialog")
    }

    /// Drive AE-9: the disk strip's words sit 12 pt in from the window
    /// edge, not flush with it.
    #[test]
    fn the_disk_strip_is_inset_from_the_edge() {
        let pal = crate::theme::builtin("Light");
        let ctx = egui::Context::default();
        let mut doc = Document::new_untitled(crate::doc::Mode::Read);
        doc.missing = true;
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| disk_strip(ui, &doc, &pal));
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let left = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().contains("deleted on disk") => {
                    Some(t.visual_bounding_rect().left())
                }
                _ => None,
            })
            .expect("no strip");
        assert!(left >= crate::style::S3, "the strip starts at {left}");
    }

    /// R-Q22: Enter presses the default whatever has focus (Apple's alerts),
    /// so Enter never discards; Space presses the focused button.
    #[test]
    fn enter_presses_the_default_and_space_the_focused() {
        let pal = crate::theme::builtin("Light");
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let pressed = |(buttons, default): (&[&str], usize), tabs: usize, last: egui::Key| {
            let ctx = crate::style::tests::still_ctx(&pal);
            let mut feed = vec![vec![], vec![]];
            for _ in 0..tabs {
                feed.push(vec![key(egui::Key::Tab)]);
                feed.push(vec![]);
            }
            feed.push(vec![key(last)]);
            feed.push(vec![]);
            let mut answer = None;
            for events in feed {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(980.0, 720.0),
                    )),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    let a = ask(ui.ctx(), &pal, "t", "Q?", None, buttons, default);
                    answer = answer.or(a);
                });
                out.textures_delta.clear();
            }
            answer
        };
        // Tab from Save lands on Don't save.
        assert_eq!(
            pressed(UNSAVED, 1, egui::Key::Enter),
            Some(UNSAVED.1),
            "Enter on a focused Don't save"
        );
        assert_eq!(
            pressed(UNSAVED, 1, egui::Key::Space),
            Some(0),
            "Space on a focused Don't save"
        );
        let overwrite = (0..OVERWRITE.0.len())
            .find(|&t| {
                pressed(OVERWRITE, t, egui::Key::Space)
                    .is_some_and(|a| OVERWRITE.0[a] == "Overwrite")
            })
            .expect("Overwrite is reachable by Tab and Space");
        assert_eq!(
            pressed(OVERWRITE, overwrite, egui::Key::Enter),
            Some(OVERWRITE.1),
            "Enter on a focused Overwrite"
        );
    }

    /// Drive a11y R3-2, edit-read F7: Tab walks the buttons as they are
    /// seen, leading to trailing (Save, the default, wraps to Don't save),
    /// and Shift+Tab walks back.
    #[test]
    fn tab_walks_the_buttons_in_reading_order() {
        let pal = crate::theme::builtin("Light");
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let pressed = |tabs: usize, shift: bool| {
            let ctx = crate::style::tests::still_ctx(&pal);
            let m = match shift {
                true => egui::Modifiers::SHIFT,
                false => egui::Modifiers::NONE,
            };
            let mut feed = vec![vec![], vec![]];
            for _ in 0..tabs {
                feed.push(vec![key(egui::Key::Tab, m)]);
                feed.push(vec![]);
            }
            feed.push(vec![key(egui::Key::Space, egui::Modifiers::NONE)]);
            feed.push(vec![]);
            let mut answer = None;
            for events in feed {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(980.0, 720.0),
                    )),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    let a = ask(
                        ui.ctx(),
                        &pal,
                        "t",
                        "Save changes to notes.md?",
                        None,
                        &["Don't save", "Cancel", "Save"],
                        2,
                    );
                    answer = answer.or(a);
                });
                out.textures_delta.clear();
            }
            answer
        };
        assert_eq!(pressed(0, false), Some(2), "Save is not the default");
        assert_eq!(pressed(1, false), Some(0), "Tab from Save");
        assert_eq!(pressed(2, false), Some(1), "Tab twice");
        assert_eq!(pressed(3, false), Some(2), "Tab three times");
        assert_eq!(pressed(1, true), Some(1), "Shift+Tab from Save");
    }

    /// Drive N6, NEW-12: the close question's buttons end at the card's
    /// trailing text edge, and nothing moves when the keyboard moves between
    /// them.
    #[test]
    fn the_buttons_sit_on_the_trailing_edge_and_hold_still() {
        let pal = crate::theme::builtin("Light");
        let ctx = crate::style::tests::still_ctx(&pal);
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut seen = Vec::new();
        for events in [vec![], vec![tab.clone()], vec![tab]] {
            let mut shapes = Vec::new();
            for e in [events, vec![], vec![]] {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(980.0, 720.0),
                    )),
                    events: e,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    ask(
                        ui.ctx(),
                        &pal,
                        "t",
                        "Save changes to notes.md?",
                        Some("Your changes will be lost if you don't save them."),
                        &["Don't save", "Cancel", "Save"],
                        2,
                    );
                });
                out.textures_delta.clear();
                shapes = out.shapes;
            }
            let card = crate::style::tests::rects(&shapes)
                .into_iter()
                .find(|r| r.fill == pal.bar.0)
                .expect("no dialog")
                .rect;
            let at = |want: &str| {
                shapes
                    .iter()
                    .find_map(|c| match &c.shape {
                        egui::Shape::Text(t) if t.galley.text() == want => {
                            Some(t.visual_bounding_rect())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("no {want:?}"))
            };
            let save = at("Save");
            let gap = card.right() - save.right();
            assert!(gap <= 32.0, "Save ends {gap} px short of the card's edge");
            // Only the default is filled: a focused Cancel shows its ring,
            // never the default's look.
            let cancel = at("Cancel").center();
            let filled = crate::style::tests::rects(&shapes)
                .into_iter()
                .filter(|r| {
                    r.rect.width() < card.width() && r.fill.a() > 0 && r.rect.contains(cancel)
                })
                .count();
            assert_eq!(filled, 0, "Cancel is filled like the default");
            seen.push((card, at("Cancel"), save));
        }
        assert!(
            seen.windows(2).all(|w| w[0] == w[1]),
            "the dialog moved as focus moved: {seen:?}"
        );
    }

    /// Draws a question for a few frames and returns its last frame's shapes.
    fn shown(pal: &Palette, buttons: &[&str], focus: usize) -> Vec<egui::epaint::ClippedShape> {
        let ctx = crate::style::tests::still_ctx(pal);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 600.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                ask(ui.ctx(), pal, "t", "Save?", None, buttons, focus);
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        shapes
    }

    /// A button's label colour and the button fills under its centre.
    fn look(
        shapes: &[egui::epaint::ClippedShape],
        label: &str,
    ) -> (egui::Color32, Vec<egui::Color32>) {
        let (at, colour) = shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some((
                    t.visual_bounding_rect().center(),
                    t.galley.job.sections[0].format.color,
                )),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {label:?}"));
        let fills = crate::style::tests::rects(shapes)
            .into_iter()
            .filter(|r| r.rect.width() < 200.0 && r.fill.a() > 0 && r.rect.contains(at))
            .map(|r| r.fill)
            .collect();
        (colour, fills)
    }

    /// Drive A3 (ruling A3): a dialog's default button takes the mode tab's
    /// accent fill and a page-coloured label; the other buttons stay unfilled.
    #[test]
    fn the_default_button_is_accent_filled_with_a_page_label() {
        for k in crate::theme::ThemeKind::ALL {
            let pal = k.palette();
            let shapes = shown(&pal, &["Don't save", "Cancel", "Save"], 2);
            let (colour, fills) = look(&shapes, "Save");
            assert_eq!(fills, vec![crate::corner::fill(&pal)], "{k:?}: Save's fill");
            assert_eq!(colour, pal.page.0, "{k:?}: Save's label");
            for other in ["Don't save", "Cancel"] {
                let (colour, fills) = look(&shapes, other);
                assert!(fills.is_empty(), "{k:?}: {other} is filled {fills:?}");
                assert_eq!(colour, pal.ink.0, "{k:?}: {other}'s label");
            }
        }
    }

    /// Ruling A3: the filled default mixes a little toward ink under the
    /// pointer and a little more while pressed, never egui's own states.
    #[test]
    fn the_filled_default_tones_toward_ink_on_hover_and_press() {
        let pal = crate::theme::builtin("Light");
        let fill = crate::corner::fill(&pal);
        let save = crate::style::tests::rects(&shown(&pal, &["Cancel", "Save"], 1))
            .into_iter()
            .find(|r| r.fill == fill)
            .expect("no Save")
            .rect
            .center();
        let ctx = crate::style::tests::still_ctx(&pal);
        let fill_with = |events: Vec<egui::Event>| {
            let mut shapes = Vec::new();
            for e in [vec![], events, vec![]] {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900.0, 600.0),
                    )),
                    events: e,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    ask(ui.ctx(), &pal, "t", "Save?", None, &["Cancel", "Save"], 1);
                });
                out.textures_delta.clear();
                shapes = out.shapes;
            }
            look(&shapes, "Save").1
        };
        let hover = fill_with(vec![egui::Event::PointerMoved(save)]);
        assert_eq!(hover, vec![fill.lerp_to_gamma(pal.ink.0, 0.10)], "hover");
        let press = fill_with(vec![egui::Event::PointerButton {
            pos: save,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert_eq!(press, vec![fill.lerp_to_gamma(pal.ink.0, 0.20)], "pressed");
    }

    /// Ruling A3: at most one button per dialog is filled, and a destructive
    /// answer is never the default, so never filled.
    #[test]
    fn a_destructive_answer_is_never_the_filled_default() {
        let destructive = ["Don't save", "Overwrite", "Discard"];
        let pal = crate::theme::builtin("Dark");
        for (buttons, focus) in [UNSAVED, OVERWRITE, RECOVERED] {
            assert!(
                !destructive.contains(&buttons[focus]),
                "{} is the default",
                buttons[focus]
            );
            let shapes = shown(&pal, buttons, focus);
            let filled: Vec<_> = (buttons.iter())
                .filter(|l| !look(&shapes, l).1.is_empty())
                .collect();
            assert_eq!(filled, vec![&buttons[focus]], "{buttons:?}");
        }
    }

    /// R-T2, R-O1 rule 5: a dialog's text sits 16 px from its edge.
    #[test]
    fn a_dialog_pads_its_text_16() {
        let f = frame(&egui::Style::default());
        assert_eq!(f.inner_margin, egui::Margin::same(16));
    }

    /// R-T2: a dialog floats, so all four corners take the panel radius.
    #[test]
    fn a_dialog_rounds_at_the_panel_radius() {
        assert_eq!(dialog_frame().corner_radius, crate::style::PANEL.into());
    }
}
