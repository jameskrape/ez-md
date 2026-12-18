//! The copy control: copies the whole document's Markdown as it stands,
//! unsaved edits included (R-F19).

use super::Env;
use crate::doc::Document;
use crate::toast::Toast;
use eframe::egui::{self, Rect, RichText, Sense};

pub fn copy_all(
    ctx: &egui::Context,
    text: &str,
    toast: &mut Toast,
    place: crate::settings::CopyButton,
) {
    ctx.copy_text(text.to_owned());
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(copied_id(), now));
    // In the bar the button itself reads "Copied" (R-K4); elsewhere a toast says so.
    if place != crate::settings::CopyButton::Bar {
        toast.show(ctx, "Copied");
    }
}

/// Draws the control at the top right of `area`, fixed to the viewport.
pub fn button(ui: &mut egui::Ui, area: Rect, doc: &Document, env: &mut Env) {
    let rect = super::copy_rect(area);
    let resp = ui.interact(rect, ui.scope_id().with(("copy", doc.id)), Sense::click());
    let color = if resp.hovered() || resp.has_focus() {
        env.pal.ink.0
    } else {
        // The secondary text role: 4.5:1 on the page in every theme (review 07 N5).
        env.pal.tab_inactive.0
    };
    // Always filled, so Source text running under the label stays readable (review 02 N1).
    let fill = if resp.hovered() || resp.has_focus() {
        env.pal.bar.0
    } else {
        env.pal.page.0
    };
    ui.painter()
        .rect_filled(rect, crate::style::control(ui.visuals()), fill);
    if resp.has_focus() {
        crate::ui_bar::focus_ring(ui.painter(), rect, env.pal);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Copy document",
        egui::FontId::proportional(env.settings.layout.ui_text_size),
        color,
    );
    let resp = resp.on_hover_text(RichText::new("Copy the Markdown (Ctrl+Shift+C)"));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Copy document"));
    if resp.clicked() {
        copy_all(ui.ctx(), &doc.text, env.toast, env.settings.copy_button);
    }
}

/// When the bar's Copy last copied, so it can read "Copied" for a while.
pub fn copied_at(ctx: &egui::Context) -> Option<f64> {
    ctx.data(|d| d.get_temp::<f64>(copied_id()))
}

fn copied_id() -> egui::Id {
    egui::Id::unique("copy-all-at")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::CopyButton;

    /// Copies once in a headless frame; returns (copied text, toast shown,
    /// time recorded for the bar).
    fn copy_with(place: CopyButton) -> (bool, bool, bool) {
        let ctx = egui::Context::default();
        let mut toast = Toast::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            copy_all(ui.ctx(), "# Notes", &mut toast, place);
        });
        out.textures_delta.clear();
        let copied = out
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c, egui::OutputCommand::CopyText(t) if t == "# Notes"));
        (copied, toast.is_showing(), copied_at(&ctx).is_some())
    }

    /// R-K4: with the button hidden Ctrl+Shift+C still copies and says so; in
    /// the bar the button itself says "Copied", so no toast repeats it.
    #[test]
    fn copy_all_says_copied_where_the_button_is() {
        assert_eq!(copy_with(CopyButton::Hidden), (true, true, true));
        assert_eq!(copy_with(CopyButton::Page), (true, true, true));
        assert_eq!(copy_with(CopyButton::Bar), (true, false, true));
    }
}
