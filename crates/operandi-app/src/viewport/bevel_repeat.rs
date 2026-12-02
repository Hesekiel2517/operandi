//! Polygon Bevel's middle press (Jason, 2026-12-02): keep the bevel just
//! made and start a new step on its caps with the same Shift and Inset (a
//! repeat), shown at once. A drag then changes only the new step's Shift,
//! along the polygons' normal, through the Shift arrow's own drag. The press
//! and its drag are one tweak, like a Shift+drag (the press holds the
//! pointer in `non_primary_press`).
use super::*;

/// The Bevel handle a repeat's drag uses: the Shift arrow, which follows the
/// polygons' normal (`handle_axis`).
const BEVEL_SHIFT_HANDLE: usize = 0;

/// The status line when a middle press finds no bevel to repeat.
const NOTHING_TO_REPEAT: &str = "Nothing to repeat yet: pull a bevel first";

impl Operandi {
    /// Whether a middle press with `modifiers` repeats Polygon Bevel: a
    /// plain press, no navigation preset or drag-layer row claiming the
    /// middle button, and not under the Screen falloff's rule (as the
    /// Shift+click bevel, MN-03.3).
    pub(super) fn bevel_repeat_applies(
        &self,
        button: PointerButton,
        modifiers: egui::Modifiers,
    ) -> bool {
        button == PointerButton::Middle
            && modifiers.is_none()
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool == Tool::Bevel)
            && self
                .haul_tool(operandi_core::haul::Button::Middle)
                .is_none()
            && !self.screen_fresh_rule()
    }

    /// Starts the repeat and returns the drag that shapes it, or `Blocked`
    /// (with the reason on the status line) when nothing has been pulled.
    pub(super) fn bevel_repeat_press(&mut self) -> input::GestureKind {
        let Some(live) = self.editor.session.live.clone() else {
            return input::GestureKind::Blocked;
        };
        if self.editor.scene == live.base {
            self.status = NOTHING_TO_REPEAT.into();
            return input::GestureKind::Blocked;
        }
        // Continue zeroes the new step's values; the repeat puts the
        // previous step's back.
        if !self.run_ok(Command::Continue) {
            return input::GestureKind::Blocked;
        }
        self.preview_repeated_bevel(live.params.shift, live.params.inset);
        match i2_route::capture(&mut self.editor, BEVEL_SHIFT_HANDLE, false) {
            Ok((params, ticket)) => {
                self.i2_gesture_ticket = ticket;
                self.clear_fields();
                input::GestureKind::Handle(BEVEL_SHIFT_HANDLE, params, Tool::Bevel)
            }
            Err(e) => {
                self.status = e;
                input::GestureKind::Blocked
            }
        }
    }

    /// Shows the fresh step with the previous step's Shift and Inset.
    fn preview_repeated_bevel(&mut self, shift: f64, inset: f64) {
        let Some(mut params) = self.editor.session.live.as_ref().map(|l| l.params.clone()) else {
            return;
        };
        params.shift = shift;
        params.inset = inset;
        self.run(Command::Preview(params));
    }
}
