//! Cable Sim's bake rows in the Properties panel: what the bake holds,
//! Simulate (bakes and saves the result with the step, one undo step) and
//! Check Pins (reports the pin assignment, writes nothing), and the log of
//! the last run. The work is `operandi_core::meshop_cable_sim::simulate`,
//! the same as the `cable.simulate` command (UIC: buttons, menus and
//! commands go through the same operation).

use eframe::egui;

/// Draws the section; returns a line for the status bar when a run failed.
pub(crate) fn section(
    ui: &mut egui::Ui,
    scene: &operandi_core::Scene,
    values: &serde_json::Value,
    item: u64,
    op: u64,
    changes: &mut serde_json::Map<String, serde_json::Value>,
) -> Option<String> {
    use crate::form::rows;
    let log_id = egui::Id::new(("cable-sim-log", item, op));
    let cache = &values["cache"];
    let mut failed = None;
    rows::section(ui, "Bake", false, |ui| {
        let shown = if cache.is_null() {
            "Not simulated".to_owned()
        } else {
            let samples = cache["times"].as_array().map_or(0, Vec::len);
            let particles = cache["particles"].as_u64().unwrap_or(0);
            format!("{samples} samples, {particles} particles")
        };
        rows::value(ui, "Baked", &shown);
        let ctx = ui.ctx().clone();
        let mut run = |check_only: bool| match operandi_core::meshop_cable_sim::simulate(
            scene, item, op, check_only,
        ) {
            Ok(report) => {
                if let Some(c) = report.cache
                    && let Ok(v) = serde_json::to_value(c)
                {
                    changes.insert("cache".into(), v);
                }
                ctx.data_mut(|d| d.insert_temp(log_id, report.lines.join("\n")));
            }
            Err(e) => {
                ctx.data_mut(|d| d.insert_temp(log_id, e.to_string()));
                failed = Some(e.to_string());
            }
        };
        if rows::button(ui, "Simulate")
            .on_hover_text(
                "Pin the cable's ends to the parts they run into and bake every sample \
                 from Start Frame to End Frame; the bake is saved with the scene",
            )
            .clicked()
        {
            run(false);
        }
        if rows::button(ui, "Check Pins")
            .on_hover_text("Report which part each cable end is pinned to, without baking")
            .clicked()
        {
            run(true);
        }
        let log: Option<String> = ui.data(|d| d.get_temp(log_id));
        let log = log.or_else(|| {
            cache["notes"]
                .as_str()
                .filter(|n| !n.is_empty())
                .map(String::from)
        });
        if let Some(log) = log {
            rows::note(ui, &log);
        }
        rows::note(
            ui,
            "Draw the cable's ends into the clamps they belong to. Empty Pin Items and \
             Colliders mean every other shown mesh. Simulate again after changing the \
             curves, the bake settings or the scene's animation.",
        );
    });
    failed
}
