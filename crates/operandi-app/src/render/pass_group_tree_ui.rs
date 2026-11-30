//! Render pass groups in the Groups panel (GitHub #188): each pass group
//! is a row of its own, with three parts under it, **Passes**, **Items**
//! and **Channels**, where its members are added and taken out again.
//!
//! - Passes: click a pass to activate it (the eye shows the active one;
//!   clicking it again deactivates the group). "(add pass)" makes a new
//!   pass and activates it. Double-click renames.
//! - Items: right-click Items to add or remove the selected items; click
//!   Items to select them. An item's own menu removes it (with or without
//!   its channels).
//! - Channels: right-click Channels to add or remove the selected
//!   channels; a channel's menu removes it.
//!
//! Every change runs as an `operandi.passGroup.*` / `operandi.pass.*`
//! command line, so it is one undo step and shows in the Command History.
//! The rows sit below the item groups (UIC-153's tree list); provisional
//! layout, RP-Q11 / RP-Q12 in docs/SPECIFICATION_QUESTIONS.md.
use crate::Operandi;
use crate::groups_ui::{GroupKey, PassPart};
use crate::icons::Icon;
use crate::tree_list::{Cell, ClickHow, RowIcon, Selected, TreeRow};
use crate::unavailable::Gate;
use eframe::egui::{self, Button, Ui};

fn open_key(key: GroupKey) -> egui::Id {
    egui::Id::new(("pass-group-open", key))
}

/// Pass groups start open down to their parts, as a new group is
/// usually being filled.
fn is_open(ctx: &egui::Context, key: GroupKey) -> bool {
    let default = matches!(key, GroupKey::PassGroup(_));
    ctx.data(|d| d.get_temp(open_key(key)).unwrap_or(default))
}

/// `{text}` when a command line needs grouping marks.
fn arg(text: &str) -> String {
    if text.is_empty() || text.contains([' ', '{', '}', '"', '\t', ',']) {
        format!("{{{}}}", text.replace(['{', '}'], ""))
    } else {
        text.to_owned()
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Operandi {
    /// The Groups panel's rows for every render pass group.
    pub(crate) fn pass_group_rows(
        &self,
        ctx: &egui::Context,
        selection: &[u64],
    ) -> Vec<TreeRow<GroupKey>> {
        let scene = &self.editor.scene;
        let current = scene.render_passes.current;
        let mut rows = Vec::new();
        for g in &scene.render_passes.groups {
            let gid = g.id;
            let key = GroupKey::PassGroup(gid);
            let open = is_open(ctx, key);
            let mut row = TreeRow::new(key, 0, g.name.clone(), 2);
            row.icon = RowIcon::Icon(Icon::Render);
            row.disclosure = Some(open);
            row.renamable = true;
            row.style.empty = g.channels.is_empty() && g.items.is_empty();
            row.selected = if current == Some(gid) {
                Selected::Primary
            } else {
                Selected::No
            };
            row.tip = Some(format!(
                "Render pass group · {} : {} : {}",
                plural(g.channels.len(), "Channel", "Channels"),
                plural(g.items.len(), "Item", "Items"),
                plural(g.passes.len(), "Pass", "Passes")
            ));
            rows.push(row);
            if !open {
                continue;
            }
            for part in [PassPart::Passes, PassPart::Items, PassPart::Channels] {
                let key = GroupKey::PassPart(gid, part);
                let count = match part {
                    PassPart::Passes => g.passes.len(),
                    PassPart::Items => g.items.len(),
                    PassPart::Channels => g.channels.len(),
                };
                let open = is_open(ctx, key);
                let mut row = TreeRow::new(key, 1, part.label(), 2);
                // Passes always has its "(add pass)" row under it.
                row.disclosure = (count > 0 || part == PassPart::Passes).then_some(open);
                row.style.empty = count == 0;
                row.tip = Some(part.tip().into());
                row.fixed = true;
                rows.push(row);
                if !open {
                    continue;
                }
                match part {
                    PassPart::Passes => {
                        for p in &g.passes {
                            let mut row =
                                TreeRow::new(GroupKey::Pass(gid, p.id), 2, p.name.clone(), 2);
                            row.icon = RowIcon::Icon(Icon::Render);
                            row.renamable = true;
                            row.style.dimmed = !p.render;
                            row.selected = if g.active == Some(p.id) {
                                Selected::Primary
                            } else {
                                Selected::No
                            };
                            row.cells[0] = Cell::Toggle {
                                dimmed: false,
                                on: g.active == Some(p.id),
                                tip: "The active pass · click to switch, again to deactivate"
                                    .into(),
                            };
                            row.tip = Some(format!(
                                "{} stored · click to activate",
                                plural(p.values.len(), "value", "values")
                            ));
                            rows.push(row);
                        }
                        let mut row = TreeRow::new(GroupKey::AddPass(gid), 2, "(add pass)", 2);
                        row.style.italic = true;
                        row.style.empty = true;
                        row.tip = Some("A new pass, made active".into());
                        row.fixed = true;
                        rows.push(row);
                    }
                    PassPart::Items => {
                        for id in &g.items {
                            let Some(item) = scene.item(*id) else {
                                continue;
                            };
                            let mut row =
                                TreeRow::new(GroupKey::PassItem(gid, *id), 2, item.name.clone(), 2);
                            row.icon = RowIcon::Icon(Icon::Cube);
                            row.tint = item.common.editor_color.map(crate::theme::editor_color);
                            row.style.dimmed = !item.visible;
                            row.selected = if scene.selection.item == Some(*id) {
                                Selected::Primary
                            } else if selection.contains(id) {
                                Selected::Yes
                            } else {
                                Selected::No
                            };
                            rows.push(row);
                        }
                    }
                    PassPart::Channels => {
                        for (k, a) in g.channels.iter().enumerate() {
                            // "Rotation X  Directional Light": channel, then its owner.
                            let name = format!("{}  {}", a.name, a.owner(scene));
                            let mut row = TreeRow::new(GroupKey::PassChannel(gid, k), 2, name, 2);
                            row.icon = RowIcon::Icon(Icon::KeyChannels);
                            row.tip = Some(a.label(scene));
                            rows.push(row);
                        }
                    }
                }
            }
        }
        rows
    }

    /// Groups › New Pass Group: a render pass group holding the selected
    /// channels and items, one undo step; it becomes current.
    pub(crate) fn new_pass_group_from_selection(&mut self) {
        let items = self.editor.scene.selected_items();
        let mut line = "operandi.passGroup.create name:{Render Pass}".to_owned();
        if !items.is_empty() {
            let ids = items
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            line.push_str(&format!(" items:{ids}"));
        }
        self.execute(&line);
    }

    /// Whether `key` is one of the pass group rows.
    pub(crate) fn is_pass_key(key: GroupKey) -> bool {
        !matches!(key, GroupKey::Group(_) | GroupKey::Member(..))
    }

    /// The right-click menu of a pass group row.
    pub(crate) fn pass_group_menu(
        &mut self,
        ui: &mut Ui,
        key: GroupKey,
        selection: &[u64],
        rename: &mut dyn FnMut(),
    ) {
        let items = selection.len();
        let channels = self.editor.anim.selected_channels.len();
        let item_ids = selection
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let mut line: Option<String> = None;
        let need_items = || crate::unavailable::unless(items > 0, "Select some items first");
        let need_channels = || {
            crate::unavailable::unless(
                channels > 0,
                "Select channels first (click their labels in Properties or Channels)",
            )
        };
        let add_items = |ui: &mut Ui, gid: u64, line: &mut Option<String>| {
            if ui
                .gated(
                    need_items(),
                    Button::new(format!("Add Selected Items ({items})")),
                )
                .on_hover_text("Add the selected items to the pass group's Items")
                .clicked()
            {
                *line = Some(format!(
                    "operandi.passGroup.addItems group:{gid} items:{item_ids}"
                ));
                ui.close();
            }
        };
        let add_channels = |ui: &mut Ui, gid: u64, line: &mut Option<String>| {
            if ui
                .gated(
                    need_channels(),
                    Button::new(format!("Add Selected Channels ({channels})")),
                )
                .on_hover_text("Add the selected channels, so the passes can override them")
                .clicked()
            {
                *line = Some(format!("operandi.passGroup.addChannels group:{gid}"));
                ui.close();
            }
        };
        match key {
            GroupKey::PassGroup(gid) => {
                if ui.button("Rename…").clicked() {
                    rename();
                    ui.close();
                }
                if ui
                    .button("Delete Pass Group")
                    .on_hover_text("Delete the group and its passes; the base values come back")
                    .clicked()
                {
                    line = Some(format!("operandi.passGroup.delete group:{gid}"));
                    ui.close();
                }
                ui.separator();
                add_items(ui, gid, &mut line);
                add_channels(ui, gid, &mut line);
                if ui.button("New Pass").clicked() {
                    line = Some(format!("operandi.pass.create group:{gid} activate:true"));
                    ui.close();
                }
            }
            GroupKey::PassPart(gid, PassPart::Passes) | GroupKey::AddPass(gid) => {
                if ui.button("New Pass").clicked() {
                    line = Some(format!("operandi.pass.create group:{gid} activate:true"));
                    ui.close();
                }
                if ui.button("Deactivate Passes").clicked() {
                    line = Some(format!("operandi.pass.activate group:{gid} pass:none"));
                    ui.close();
                }
            }
            GroupKey::PassPart(gid, PassPart::Items) => {
                add_items(ui, gid, &mut line);
                if ui
                    .gated(
                        need_items(),
                        Button::new(format!("Add Selected Items with Visibility ({items})")),
                    )
                    .on_hover_text(
                        "Add the items and their Visible channel, so passes can show or hide them",
                    )
                    .clicked()
                {
                    line = Some(format!(
                        "operandi.passGroup.addItems group:{gid} items:{item_ids} channels:visible"
                    ));
                    ui.close();
                }
                if ui
                    .gated(
                        need_items(),
                        Button::new(format!("Remove Selected Items ({items})")),
                    )
                    .on_hover_text("Take the selected items out of Items; their channels stay")
                    .clicked()
                {
                    line = Some(format!(
                        "operandi.passGroup.removeItems group:{gid} items:{item_ids}"
                    ));
                    ui.close();
                }
                if ui
                    .gated(
                        need_items(),
                        Button::new("Remove Selected Items and Their Channels"),
                    )
                    .on_hover_text(
                        "Also take their channels out of the group (their pass values go)",
                    )
                    .clicked()
                {
                    line = Some(format!(
                        "operandi.passGroup.removeItems group:{gid} items:{item_ids} channels:true"
                    ));
                    ui.close();
                }
                ui.separator();
                if ui.button("Remove All Items").clicked() {
                    line = Some(format!(
                        "operandi.passGroup.removeItems group:{gid} all:true"
                    ));
                    ui.close();
                }
            }
            GroupKey::PassPart(gid, PassPart::Channels) => {
                add_channels(ui, gid, &mut line);
                if ui
                    .gated(
                        need_channels(),
                        Button::new(format!("Remove Selected Channels ({channels})")),
                    )
                    .on_hover_text("Take the selected channels out; their pass values go")
                    .clicked()
                {
                    line = Some(format!("operandi.passGroup.removeChannels group:{gid}"));
                    ui.close();
                }
                ui.separator();
                if ui.button("Remove All Channels").clicked() {
                    line = Some(format!(
                        "operandi.passGroup.removeChannels group:{gid} all:true"
                    ));
                    ui.close();
                }
            }
            GroupKey::Pass(_, pid) => {
                if ui.button("Activate").clicked() {
                    line = Some(format!("operandi.pass.activate pass:{pid}"));
                    ui.close();
                }
                if ui.button("Rename…").clicked() {
                    rename();
                    ui.close();
                }
                if ui.button("Duplicate").clicked() {
                    line = Some(format!("operandi.pass.duplicate pass:{pid}"));
                    ui.close();
                }
                if ui.button("Delete Pass").clicked() {
                    line = Some(format!("operandi.pass.delete pass:{pid}"));
                    ui.close();
                }
            }
            GroupKey::PassItem(gid, id) => {
                if ui
                    .button("Remove from Pass Group")
                    .on_hover_text("Take the item out of Items; its channels stay")
                    .clicked()
                {
                    line = Some(format!(
                        "operandi.passGroup.removeItems group:{gid} items:{id}"
                    ));
                    ui.close();
                }
                if ui
                    .button("Remove with Its Channels")
                    .on_hover_text("Also take its channels out of the group")
                    .clicked()
                {
                    line = Some(format!(
                        "operandi.passGroup.removeItems group:{gid} items:{id} channels:true"
                    ));
                    ui.close();
                }
            }
            GroupKey::PassChannel(gid, k) => {
                let addr = self
                    .editor
                    .scene
                    .pass_group(gid)
                    .and_then(|g| g.channels.get(k))
                    .map(|a| a.text());
                if let Some(addr) = addr
                    && ui
                        .button("Remove from Pass Group")
                        .on_hover_text("Its pass values go; with a pass active the base comes back")
                        .clicked()
                {
                    line = Some(format!(
                        "operandi.passGroup.removeChannels group:{gid} channels:{}",
                        arg(&addr)
                    ));
                    ui.close();
                }
            }
            GroupKey::Group(_) | GroupKey::Member(..) => {}
        }
        if let Some(line) = line {
            self.execute(&line);
        }
    }

    /// A click on a pass group row.
    pub(crate) fn pass_group_click(&mut self, key: GroupKey, how: ClickHow) {
        let scene = &self.editor.scene;
        match key {
            GroupKey::PassGroup(gid) => {
                self.execute(&format!("operandi.passGroup.current group:{gid}"));
            }
            GroupKey::PassPart(gid, PassPart::Items) => {
                let items: Vec<u64> = scene
                    .pass_group(gid)
                    .map(|g| g.items.clone())
                    .unwrap_or_default();
                if !items.is_empty() {
                    self.run(operandi_core::Command::SelectItems(items));
                }
            }
            GroupKey::PassPart(..) => {}
            GroupKey::Pass(gid, pid) => {
                if scene.pass_group(gid).and_then(|g| g.active) != Some(pid) {
                    self.execute(&format!("operandi.pass.activate pass:{pid}"));
                }
            }
            GroupKey::AddPass(gid) => {
                self.execute(&format!("operandi.pass.create group:{gid} activate:true"));
            }
            GroupKey::PassItem(_, id) => match how {
                ClickHow::Toggle => self.run(operandi_core::Command::ToggleItemSelection(id)),
                _ => self.run(operandi_core::Command::SelectItem(Some(id))),
            },
            GroupKey::PassChannel(..) | GroupKey::Group(_) | GroupKey::Member(..) => {}
        }
    }

    /// The eye of a pass row: switch to it, or deactivate when it is active.
    pub(crate) fn pass_group_toggle(&mut self, key: GroupKey) {
        if let GroupKey::Pass(gid, pid) = key {
            let active = self.editor.scene.pass_group(gid).and_then(|g| g.active);
            let line = if active == Some(pid) {
                format!("operandi.pass.activate group:{gid} pass:none")
            } else {
                format!("operandi.pass.activate pass:{pid}")
            };
            self.execute(&line);
        }
    }

    /// Opens or closes a pass group row's children.
    pub(crate) fn pass_group_disclosure(ctx: &egui::Context, key: GroupKey) {
        let open = is_open(ctx, key);
        ctx.data_mut(|d| d.insert_temp(open_key(key), !open));
    }

    /// A rename typed into a pass group or pass row.
    pub(crate) fn pass_group_rename(&mut self, key: GroupKey, name: &str) {
        let line = match key {
            GroupKey::PassGroup(gid) => {
                format!("operandi.passGroup.rename group:{gid} name:{}", arg(name))
            }
            GroupKey::Pass(_, pid) => format!("operandi.pass.rename pass:{pid} name:{}", arg(name)),
            _ => return,
        };
        self.execute(&line);
    }
}

impl PassPart {
    fn label(self) -> &'static str {
        match self {
            PassPart::Passes => "Passes",
            PassPart::Items => "Items",
            PassPart::Channels => "Channels",
        }
    }
    fn tip(self) -> &'static str {
        match self {
            PassPart::Passes => "The group's passes · right-click for New Pass",
            PassPart::Items => {
                "The group's items · click to select them, right-click to add or remove"
            }
            PassPart::Channels => "The channels the passes override · right-click to add or remove",
        }
    }
}
