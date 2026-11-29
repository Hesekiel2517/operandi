//! MU-71: muscles wobble live in the 3D view while their ends are moved
//! by hand with playback stopped, and settle within about half a second
//! of letting go. The wobble is this view's only: it is never saved and
//! nothing but the view's own drawing evaluates inside a live frame, so
//! playing, scrubbing, renders and the test bridge keep MU-31 (the same
//! frame always looks the same).
use operandi_core::muscle::{self, LiveJiggle};
use operandi_core::{Editor, Scene};

#[derive(Default)]
pub(crate) struct MuscleLive {
    jiggle: LiveJiggle,
    /// When the view last drew, for the spring's clock.
    last: Option<std::time::Instant>,
}

impl MuscleLive {
    /// What the 3D view draws (`Editor::evaluated_display`), with the
    /// live wobble while playback is stopped. Asks for another frame
    /// until every muscle is still.
    pub(crate) fn display(
        &mut self,
        editor: &Editor,
        ctx: &eframe::egui::Context,
    ) -> Option<Scene> {
        // Playing has its own, repeatable jiggle (MU-30); Setup has none.
        if editor.anim.playing.is_some()
            || editor.scene.animation.setup
            || !muscle::any_jiggle(&editor.scene)
        {
            self.jiggle.reset();
            self.last = None;
            return editor.evaluated_display();
        }
        let now = std::time::Instant::now();
        let dt = self
            .last
            .map_or(0., |last| now.duration_since(last).as_secs_f64());
        self.last = Some(now);
        let shown = self
            .jiggle
            .frame(dt, editor.scene.time.current, || editor.evaluated_display());
        if self.jiggle.moving() {
            ctx.request_repaint();
        }
        shown
    }
}
