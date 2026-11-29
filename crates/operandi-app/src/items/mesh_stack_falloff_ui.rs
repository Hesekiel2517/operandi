//! Falloffs in the Mesh Stack (MSF-02..23, GitHub #43; core in
//! meshop_tool_chain.rs). Each op that takes one has a **Tool Chain** row
//! under it, holding its falloff and a dimmed **(Add Tool Chain)** row that
//! opens the Add browser with New and Existing falloffs (AB-01, MSF-21).
//! With the op selected, Properties shows one tab per falloff, named after
//! it, beside the op's own tab (MSF-04); a falloff item picked in the
//! Items list shows the same rows on its Falloff tab.
//!
//! One falloff per op for now (MSF-22): adding or linking one replaces the
//! op's falloff. The slot is typed (MSF-06): only ops whose type declares a
//! Falloffs slot show it, and it takes falloff items only.
use super::*;
use crate::tree_list::{RowIcon, TreeRow};
use operandi_core::mesh_stack_editor::OpRef;
use operandi_core::meshop_tool_chain::{FalloffEdit, FalloffKind, takes_falloff};

/// The Add browser for an op's Tool Chain.
pub(crate) const ADD_FALLOFF: &str = "add-falloff";
/// The Properties tab of a selected falloff item.
pub(crate) const FALLOFF_TAB: &str = "Falloff";
/// The Falloffs slot row's name (MSF-06, MSF-Q4).
pub(crate) const TOOL_CHAIN: &str = "Falloffs";
/// The row that opens the Add browser.
pub(crate) const ADD_TOOL_CHAIN: &str = "(Add Falloff)";

/// The Add browser's contents: New falloffs of each kind, and the scene's
/// falloff items under Existing (MSF-21). Ids are `new:<kind>` and
/// `existing:<item id>`.
pub(crate) fn falloff_catalog(scene: &operandi_core::Scene) -> crate::add_browser::Catalog {
    let mut entries: Vec<crate::add_browser::Entry> = FalloffKind::ALL
        .into_iter()
        .map(|k| crate::add_browser::Entry {
            id: format!("new:{}", k.word()),
            label: format!("{} Falloff", k.label()),
            folder: vec!["New".into()],
            icon: Some(crate::icons::Icon::Falloff),
        })
        .collect();
    entries.extend(scene.items.iter().filter(|i| i.is_falloff()).map(|i| {
        crate::add_browser::Entry {
            id: format!("existing:{}", i.id),
            label: i.name.clone(),
            folder: vec!["Existing".into()],
            icon: Some(crate::icons::Icon::Falloff),
        }
    }));
    crate::add_browser::Catalog {
        roots: vec!["New".into(), "Existing".into()],
        entries,
        plain: false,
    }
}

/// The edit an Add browser pick makes for `op`.
pub(crate) fn picked_edit(id: &str, op: OpRef) -> Option<FalloffEdit> {
    if let Some(word) = id.strip_prefix("new:") {
        return Some(FalloffEdit::Add {
            op,
            kind: FalloffKind::parse(word)?,
        });
    }
    let falloff = id.strip_prefix("existing:")?.parse().ok()?;
    Some(FalloffEdit::Link { op, falloff })
}

/// A falloff's rows: its type, then that type's values. Changing the type
/// starts a new falloff fitted to `fit` (an op's values, MSF-20, Operandi's
/// own). Returns the changed layers, if any.
pub(crate) fn falloff_layer_rows(
    ui: &mut egui::Ui,
    kept: &operandi_core::ShapeWeights,
    fit: &serde_json::Value,
) -> Option<operandi_core::ShapeWeights> {
    use crate::form::{Unit, rows};
    use operandi_core::{Falloff, FalloffShape};
    let now = FalloffKind::of(&kept.first);
    let mut pick = now;
    let options: Vec<(Option<FalloffKind>, &str)> = FalloffKind::ALL
        .into_iter()
        .map(|k| (Some(k), k.label()))
        .chain(now.is_none().then_some((None, "(other)")))
        .collect();
    rows::choice_d(
        ui,
        "Falloff Type",
        &mut pick,
        &Some(FalloffKind::Linear),
        &options,
        "What kind of falloff this is; a new type starts fitted to the operation",
    );
    if pick != now
        && let Some(kind) = pick
    {
        return Some(operandi_core::ShapeWeights {
            first: kind.fitted(fit),
            added: kept.added.clone(),
        });
    }
    let mut first = kept.first;
    let shapes = [
        (FalloffShape::Linear, "Linear"),
        (FalloffShape::EaseIn, "Ease-In"),
        (FalloffShape::EaseOut, "Ease-Out"),
        (FalloffShape::Smooth, "Smooth"),
    ];
    let vector = |ui: &mut egui::Ui, label: &str, v: &mut glam::DVec3, tip: &str| {
        let first = format!("{label} X");
        for (a, l) in [(0, first.as_str()), (1, "Y"), (2, "Z")] {
            rows::number_d(ui, l, &mut v[a], 0., Unit::Distance, -1e9..=1e9, tip);
        }
    };
    let shape_row = |ui: &mut egui::Ui, s: &mut FalloffShape| {
        rows::choice_d(
            ui,
            "Shape",
            s,
            &FalloffShape::Linear,
            &shapes,
            "How the weight fades",
        );
    };
    match &mut first {
        Falloff::Linear(f) => {
            vector(ui, "Start", &mut f.start, "Where the weight is full");
            vector(ui, "End", &mut f.end, "Where the weight is none");
            shape_row(ui, &mut f.shape);
        }
        Falloff::Radial(f) => {
            vector(ui, "Center", &mut f.center, "Where the weight is full");
            vector(
                ui,
                "Size",
                &mut f.size,
                "How far it reaches along X, Y and Z",
            );
            shape_row(ui, &mut f.shape);
        }
        Falloff::Cylinder(f) => {
            vector(ui, "Center", &mut f.center, "A point on the tube's axis");
            vector(ui, "Size", &mut f.size, "The tube's radii");
            rows::choice_d(
                ui,
                "Axis",
                &mut f.axis,
                &1,
                &[(0, "X"), (1, "Y"), (2, "Z")],
                "The tube's axis",
            );
            shape_row(ui, &mut f.shape);
        }
        Falloff::Noise(f) => {
            rows::number_d(
                ui,
                "Noise Scale",
                &mut f.scale,
                1.,
                Unit::Distance,
                -1e9..=1e9,
                "Size of the noise blobs",
            );
        }
        _ => {}
    }
    (first != kept.first && first.validate().is_ok()).then(|| operandi_core::ShapeWeights {
        first,
        added: kept.added.clone(),
    })
}

impl Operandi {
    /// The Properties tabs while an op is selected: the op's own, then one
    /// per falloff in its Tool Chain, named after it (MSF-04).
    pub(crate) fn mesh_op_tabs(&self) -> Vec<String> {
        let mut out = vec![crate::mesh_stack_ui::MESH_OP_TAB.to_owned()];
        out.extend(self.op_falloff_tabs().into_iter().map(|(name, _)| name));
        out
    }

    /// The selected op's falloff tabs, as (tab name, falloff item).
    pub(crate) fn op_falloff_tabs(&self) -> Vec<(String, u64)> {
        let Some((item, op)) = self.selected_mesh_op() else {
            return Vec::new();
        };
        let scene = &self.editor.scene;
        item.mesh_stack
            .iter()
            .flat_map(|s| &s.ops)
            .filter(|o| o.id == op)
            .flat_map(|o| &o.falloffs)
            .filter_map(|l| {
                let f = scene.item(l.falloff)?;
                Some((f.name.clone(), f.id))
            })
            .collect()
    }

    /// Adds the Tool Chain rows under op `op` of mesh `item` (MSF-02).
    pub(crate) fn tool_chain_rows(
        &self,
        item: u64,
        op: &operandi_core::mesh_stack::MeshOp,
        rows: &mut Vec<TreeRow<crate::mesh_stack_ui::OpKey>>,
    ) {
        use crate::mesh_stack_ui::OpKey;
        let mut chain = TreeRow::new(OpKey::Chain(item, op.id), 1, TOOL_CHAIN, 2);
        chain.icon = RowIcon::Icon(crate::icons::Icon::Falloff);
        chain.fixed = true;
        chain.tip = Some(
            "The falloff that shapes this operation (only this one, and any other \
             operation it is linked to)"
                .into(),
        );
        rows.push(chain);
        for link in &op.falloffs {
            let name = self
                .editor
                .scene
                .item(link.falloff)
                .filter(|i| i.is_falloff())
                .map_or_else(|| "(missing falloff)".to_owned(), |i| i.name.clone());
            let mut row = TreeRow::new(OpKey::Falloff(item, op.id, link.falloff), 2, name, 2);
            row.icon = RowIcon::Icon(crate::icons::Icon::Falloff);
            row.fixed = true;
            let picked = self.mesh_stack_falloff == Some((OpRef { item, op: op.id }, link.falloff))
                && self.editor.meshop_row
                    == Some(operandi_core::mesh_stack_editor::OpRow {
                        item,
                        op: Some(op.id),
                    });
            row.selected = if picked {
                tree_list::Selected::Primary
            } else {
                tree_list::Selected::No
            };
            let users = self.editor.scene.falloff_users(link.falloff).len();
            row.tip = Some(if users > 1 {
                format!("Shared: shapes {users} operations")
            } else {
                "Its settings are on its own tab in Properties".into()
            });
            rows.push(row);
        }
        let mut add = TreeRow::new(OpKey::AddFalloff(item, op.id), 2, ADD_TOOL_CHAIN, 2);
        add.style.dimmed = true;
        add.fixed = true;
        add.tip = Some(if op.falloffs.is_empty() {
            "Add a falloff: a new one fitted to this operation, or one already in the scene".into()
        } else {
            "Replace this operation's falloff with a new or existing one (one per operation for \
             now)"
                .into()
        });
        rows.push(add);
    }

    /// Whether an op row shows its Tool Chain: open when it has a falloff,
    /// closed otherwise (so a long stack stays short), until its
    /// disclosure arrow is clicked. `None` for ops without one.
    pub(crate) fn tool_chain_open(
        &self,
        item: u64,
        op: &operandi_core::mesh_stack::MeshOp,
    ) -> Option<bool> {
        takes_falloff(op.kind.type_id())
            .then(|| !op.falloffs.is_empty() != self.mesh_stack_toggled.contains(&(item, op.id)))
    }

    /// The Add Tool Chain browser while it's open; runs what was picked.
    pub(crate) fn add_falloff_browser(&mut self, ctx: &egui::Context) {
        let catalog = falloff_catalog(&self.editor.scene);
        if let Some(id) = self.show_add_browser(ctx, ADD_FALLOFF, "Add Falloff", catalog)
            && let Some(op) = self.add_falloff_target
            && let Some(edit) = picked_edit(&id, op)
        {
            self.run(Command::MeshOpFalloff(Box::new(edit)));
            // The new falloff's tab comes up.
            if let Some(f) = self
                .editor
                .scene
                .item(op.item)
                .and_then(|i| i.mesh_stack.as_ref())
                .and_then(|s| s.index_of(op.op).map(|n| &s.ops[n]))
                .and_then(|o| o.falloffs.first())
                .map(|l| l.falloff)
            {
                self.pick_op_falloff(op, f);
            }
        }
    }

    /// Opens the Add Tool Chain browser for `op` at `rect`.
    pub(crate) fn open_add_falloff(&mut self, op: OpRef, rect: egui::Rect) {
        self.add_falloff_target = Some(op);
        let entry = self
            .add_browsers
            .entry(ADD_FALLOFF)
            .or_insert_with(|| (Default::default(), egui::Rect::NOTHING));
        entry.0.open = true;
        entry.1 = rect;
    }

    /// Selects op `op` with its falloff `falloff`'s tab in front.
    pub(crate) fn pick_op_falloff(&mut self, op: OpRef, falloff: u64) {
        self.run(Command::MeshOpSelect(Some(
            operandi_core::mesh_stack_editor::OpRow {
                item: op.item,
                op: Some(op.op),
            },
        )));
        self.mesh_stack_falloff = Some((op, falloff));
        if let Some(name) = self.editor.scene.item(falloff).map(|i| i.name.clone()) {
            self.properties_tab = name;
        }
    }

    /// A falloff item's rows (its own tab, or the op's tab for it):
    /// type and values, who uses it, and for an op Remove from Tool Chain.
    pub(crate) fn falloff_item_rows(&mut self, ui: &mut egui::Ui, falloff: u64, op: Option<OpRef>) {
        use crate::form::rows;
        let scene = &self.editor.scene;
        let Some(item) = scene.item(falloff).filter(|i| i.is_falloff()).cloned() else {
            rows::note(ui, "This falloff is gone.");
            return;
        };
        let users = scene.falloff_users(falloff);
        // A new type is fitted to the op it's shown for, else its first user.
        let fit_op = op.or_else(|| users.first().copied());
        let fit = fit_op
            .and_then(|r| {
                let s = scene.item(r.item)?.mesh_stack.as_ref()?;
                Some(s.ops[s.index_of(r.op)?].kind.values())
            })
            .unwrap_or_default();
        let layers = item.falloff.as_ref().expect("checked").layers.clone();
        let mut next = None;
        let mut unlink = false;
        let mut select = false;
        rows::section(ui, "Falloff", false, |ui| {
            if op.is_some() {
                rows::value(ui, "Falloff", &item.name);
            }
            next = falloff_layer_rows(ui, &layers, &fit);
            rows::value(
                ui,
                "Used By",
                &match users.len() {
                    0 => "No operation".to_owned(),
                    1 => "1 operation".to_owned(),
                    n => format!("{n} operations"),
                },
            );
            if op.is_some() {
                if rows::button(ui, "Remove Falloff")
                    .on_hover_text("Unlink this falloff; the falloff item stays in the scene")
                    .clicked()
                {
                    unlink = true;
                }
                if rows::button(ui, "Select Falloff Item")
                    .on_hover_text("Select the falloff item to move, turn or scale it")
                    .clicked()
                {
                    select = true;
                }
            }
            rows::note(
                ui,
                "Read in the falloff item's own space: move, rotate or scale the item to place it. \
                 Steps that move points move them by its weight; primitives are shaped through \
                 their Falloff Scale rows. Drag its points in the view while the operation is \
                 selected.",
            );
        });
        if let Some(layers) = next {
            // One undo step per drag (SAFE-13), as the op's own fields.
            let dragging = ui.input(|i| i.pointer.any_down());
            let gesture = match self.mesh_stack_gesture {
                Some(g) if dragging => g,
                _ => crate::colour_field::next_gesture(),
            };
            self.mesh_stack_gesture = dragging.then_some(gesture);
            let previous = self.editor.history.undo_fold.replace(gesture);
            self.run(Command::MeshOpFalloff(Box::new(FalloffEdit::Set {
                falloff,
                layers,
            })));
            self.editor.history.undo_fold = previous;
        }
        if unlink && let Some(op) = op {
            self.run(Command::MeshOpFalloff(Box::new(FalloffEdit::Unlink {
                op,
                falloff,
            })));
            self.mesh_stack_falloff = None;
            self.properties_tab = crate::mesh_stack_ui::MESH_OP_TAB.to_owned();
        }
        if select {
            self.run(Command::SelectItem(Some(falloff)));
        }
    }
}
