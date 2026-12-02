//! Middle-click repeat for the geometry creation tools (middle-click repeat
//! spec v1, MR-01..07; `viewport/creation_repeat.rs`): a middle press keeps
//! the step and makes another with the same values on what it left
//! selected; a drag shapes the new step; each repeat is one undo step.
use crate::tools::drag_anywhere_tests::{Rig, TWO, bevel_handle, counts};
use crate::viewport::creation_repeat::{NOTHING_LEFT_SELECTED, NOTHING_TO_REPEAT};
use crate::*;

impl Rig {
    /// A plain middle-button drag (a click when `by` is zero).
    fn middle_drag(&mut self, from: Pos2, by: Vec2) {
        let middle = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            modifiers: Modifiers::NONE,
            button: PointerButton::Middle,
        };
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![middle(from, true)]);
        for step in 1..=4 {
            self.frame(vec![Event::PointerMoved(from + by * (step as f32 / 4.))]);
        }
        self.frame(vec![middle(from + by, false)]);
    }
    /// A middle click away from the mesh and the handles.
    fn middle_click(&mut self) {
        let corner = self.corner();
        self.middle_drag(corner, vec2(0., 0.));
    }
    /// Bevel on, with face 4 bevelled by an Inset drag and a Shift.
    fn pulled_bevel(&mut self) -> Parameters {
        self.activate(Tool::Bevel);
        let (at, dir) = bevel_handle(self, 1);
        self.drag(at, dir * -20.);
        let mut p = self.params();
        p.shift = 0.2;
        self.a.run(Command::ConfigureBevel(p));
        self.frame(vec![]);
        assert_eq!(counts(self), ONE_BEVEL, "{}", self.a.status);
        self.params()
    }
    /// `tool` on, with one step made from `set`'s values (as typing them).
    fn stepped(&mut self, tool: Tool, set: fn(&mut Parameters)) -> Parameters {
        self.activate(tool);
        let mut p = self.params();
        set(&mut p);
        assert!(
            self.a.run_ok(Command::Preview(p)),
            "{tool:?}: {}",
            self.a.status
        );
        self.frame(vec![]);
        self.params()
    }
}

/// One bevel on the grid's middle quad (as `drag_anywhere_tests::ONE`).
const ONE_BEVEL: (usize, usize) = (20, 13);

// ---- Polygon Bevel (Jason, 2026-12-02: repeat, then drag the Shift) ----

/// A middle click keeps the bevel and starts a second step with the same
/// Shift and Inset, shown at once.
#[test]
fn bevel_middle_click_repeats_the_bevel() {
    let mut rig = Rig::new(Mode::Polygon);
    let first = rig.pulled_bevel();
    rig.middle_click();
    assert_eq!(counts(&rig), TWO, "{}", rig.a.status);
    let second = rig.params();
    assert_eq!((second.shift, second.inset), (first.shift, first.inset));
    assert_eq!(rig.tool(), Some(Tool::Bevel));
    assert!(rig.a.navigation.is_none(), "the release ended the gesture");
}

/// A middle drag changes only the new step's Shift, along the normal.
#[test]
fn bevel_middle_drag_changes_the_repeat_shift() {
    let mut rig = Rig::new(Mode::Polygon);
    // The Front view looks straight down the grid's normal; Perspective
    // shows the Shift arrow side-on enough to drag along it.
    rig.a.camera.view = View::Perspective;
    rig.frame(vec![]);
    let first = rig.pulled_bevel();
    let (_, dir) = bevel_handle(&rig, 0);
    let corner = rig.corner();
    rig.middle_drag(corner, dir * 40.);
    assert_eq!(counts(&rig), TWO, "{}", rig.a.status);
    let second = rig.params();
    assert!(
        second.shift > first.shift,
        "{} {}",
        second.shift,
        first.shift
    );
    assert_eq!(second.inset, first.inset);
}

/// MR-06: with nothing pulled yet a middle press changes nothing and says
/// why.
#[test]
fn bevel_middle_press_with_nothing_pulled_does_nothing() {
    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::Bevel);
    let corner = rig.corner();
    rig.middle_drag(corner, vec2(0., -40.));
    assert_eq!(counts(&rig), (16, 9));
    assert_eq!(rig.a.status, NOTHING_TO_REPEAT);
    assert_eq!((rig.params().shift, rig.params().inset), (0., 0.));
}

/// One Undo after the middle drag takes back the new step only, as after
/// a Shift+drag.
#[test]
fn bevel_middle_drag_is_one_undo_step() {
    let mut rig = Rig::new(Mode::Polygon);
    let first = rig.pulled_bevel();
    let corner = rig.corner();
    rig.middle_drag(corner, vec2(0., -40.));
    assert_eq!(counts(&rig), TWO, "{}", rig.a.status);
    rig.a.run(Command::Undo);
    assert_eq!(counts(&rig), ONE_BEVEL, "{}", rig.a.status);
    assert_eq!(
        (rig.params().shift, rig.params().inset),
        (first.shift, first.inset)
    );
    assert_eq!(rig.tool(), Some(Tool::Bevel));
}

// ---- The other creation tools (MR-02) ----

/// One case: the tool, the mode it starts in (the rig's selection for
/// that mode) and the values of its first step.
struct Case {
    tool: Tool,
    mode: Mode,
    set: fn(&mut Parameters),
    /// The values that must carry over to the repeat.
    same: fn(&Parameters) -> Vec<f64>,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            tool: Tool::TwistBevel,
            mode: Mode::Polygon,
            set: |p| {
                p.twist_bevel.shift = 0.2;
                p.twist_bevel.inset = 0.1;
            },
            same: |p| vec![p.twist_bevel.shift, p.twist_bevel.inset],
        },
        Case {
            tool: Tool::Inset,
            mode: Mode::Polygon,
            set: |p| p.inset = 0.1,
            same: |p| vec![p.inset],
        },
        Case {
            tool: Tool::Shift,
            mode: Mode::Polygon,
            set: |p| p.shift = 0.2,
            same: |p| vec![p.shift],
        },
        Case {
            tool: Tool::SmartInset,
            mode: Mode::Polygon,
            set: |p| p.smart_inset.offset = 0.1,
            same: |p| vec![p.smart_inset.offset],
        },
        Case {
            tool: Tool::EdgeExtrude,
            mode: Mode::Edge,
            set: |p| {
                p.shift = 0.2;
                p.inset = 0.1;
            },
            same: |p| vec![p.shift, p.inset],
        },
        Case {
            tool: Tool::VertexBevel,
            mode: Mode::Vertex,
            set: |p| p.inset = 0.2,
            same: |p| vec![p.inset],
        },
        Case {
            tool: Tool::VertexExtrude,
            mode: Mode::Vertex,
            set: |p| {
                p.shift = 0.2;
                p.inset = 0.1;
            },
            same: |p| vec![p.shift, p.inset],
        },
    ]
}

/// MR-03/05: a middle click keeps the step and makes another with the same
/// values on what it left selected; the tool stays on.
#[test]
fn a_middle_click_repeats_each_creation_tool() {
    for case in cases() {
        let mut rig = Rig::new(case.mode);
        let first = rig.stepped(case.tool, case.set);
        let one = counts(&rig);
        rig.middle_click();
        let tool = case.tool;
        assert!(counts(&rig).0 > one.0, "{tool:?}: {}", rig.a.status);
        assert_eq!((case.same)(&rig.params()), (case.same)(&first), "{tool:?}");
        assert_eq!(rig.tool(), Some(tool), "{tool:?}");
        // A second click stacks a third.
        let two = counts(&rig);
        rig.middle_click();
        assert!(counts(&rig).0 > two.0, "{tool:?}: {}", rig.a.status);
    }
}

/// MR-03: each repeat is its own undo step, and Undo keeps the tool on.
#[test]
fn undo_takes_back_one_repeat() {
    for case in cases() {
        let mut rig = Rig::new(case.mode);
        rig.stepped(case.tool, case.set);
        let one = counts(&rig);
        rig.middle_click();
        let tool = case.tool;
        assert_ne!(counts(&rig), one, "{tool:?}: {}", rig.a.status);
        rig.a.run(Command::Undo);
        rig.frame(vec![]);
        assert_eq!(counts(&rig), one, "{tool:?}: {}", rig.a.status);
    }
}

/// MR-06 (provisional MR-Q3): a fresh tool with nothing made yet repeats
/// nothing and says why.
#[test]
fn nothing_made_yet_repeats_nothing() {
    for case in cases() {
        let mut rig = Rig::new(case.mode);
        rig.activate(case.tool);
        let before = counts(&rig);
        rig.middle_click();
        let tool = case.tool;
        assert_eq!(counts(&rig), before, "{tool:?}");
        assert_eq!(rig.a.status, NOTHING_TO_REPEAT, "{tool:?}");
        assert_eq!(rig.tool(), Some(tool), "{tool:?}");
    }
}

/// MR-Q2: Edge Bevel selects every edge of its strips, rungs included,
/// and the same Width on a rung (twice the Width long) closes it up, so
/// the repeat is refused: nothing changes and the status line says why.
#[test]
fn edge_bevel_refused_repeat_changes_nothing() {
    let mut rig = Rig::new(Mode::Edge);
    rig.stepped(Tool::EdgeBevel, |p| p.chamfer.offset = 0.04);
    let one = counts(&rig);
    let mesh = rig.a.editor.scene.active().unwrap().mesh.clone();
    rig.middle_click();
    assert_eq!(counts(&rig), one);
    assert_eq!(rig.a.editor.scene.active().unwrap().mesh, mesh);
    assert!(rig.a.status.starts_with("Edge Bevel"), "{}", rig.a.status);
    assert_eq!(rig.tool(), Some(Tool::EdgeBevel));
    // One Undo still takes back the bevel itself.
    rig.a.run(Command::Undo);
    rig.frame(vec![]);
    assert_eq!(counts(&rig), (16, 9), "{}", rig.a.status);
}

/// Without a repeat, Edge Bevel's middle drag still changes the current
/// bevel's Depth (its drag-layer row), as before.
#[test]
fn edge_bevel_middle_drag_without_a_repeat_changes_depth() {
    let mut rig = Rig::new(Mode::Edge);
    // Depth needs more than one row.
    let first = rig.stepped(Tool::EdgeBevel, |p| {
        p.chamfer.offset = 0.04;
        p.chamfer.segments = 3;
    });
    let one = counts(&rig);
    let corner = rig.corner();
    // Depth starts at its 100 % top: drag left for less.
    rig.middle_drag(corner, vec2(-60., 0.));
    assert_eq!(counts(&rig), one, "{}", rig.a.status);
    let second = rig.params();
    assert_eq!(second.chamfer.offset, first.chamfer.offset);
    assert_ne!(
        second.chamfer.depth, first.chamfer.depth,
        "{}",
        rig.a.status
    );
}

/// MR-04 (provisional MR-Q1): Inset's middle drag drives what its left
/// drag does (Inset, sideways), from the repeated value.
#[test]
fn inset_middle_drag_shapes_the_repeat_from_its_values() {
    let mut rig = Rig::new(Mode::Polygon);
    let first = rig.stepped(Tool::Inset, |p| p.inset = 0.1);
    let corner = rig.corner();
    rig.middle_drag(corner, vec2(-30., 0.));
    let second = rig.params();
    assert_ne!(second.inset, first.inset, "{}", rig.a.status);
    assert_ne!(second.inset, 0., "the drag starts from the repeat");
}

/// Edge Chamfer leaves nothing selected, so its repeat has nothing to act
/// on; it never falls back to every edge.
#[test]
fn edge_chamfer_repeat_needs_a_selection_left() {
    let mut rig = Rig::new(Mode::Edge);
    rig.stepped(Tool::EdgeChamfer, |p| p.chamfer.offset = 0.1);
    let one = counts(&rig);
    let selected = rig.a.editor.scene.selection.edges.len();
    rig.middle_click();
    if selected == 0 {
        assert_eq!(counts(&rig), one);
        assert_eq!(rig.a.status, NOTHING_LEFT_SELECTED);
    } else {
        assert!(counts(&rig).0 > one.0, "{}", rig.a.status);
    }
    assert_eq!(rig.tool(), Some(Tool::EdgeChamfer));
}

/// Edge Extend repeats from the edges it made, with the same offset.
#[test]
fn edge_extend_middle_click_extends_again() {
    let mut rig = Rig::new(Mode::Edge);
    rig.a.editor.scene.selection.edges = vec![(0, 1)];
    let first = rig.stepped(Tool::EdgeExtend, |p| p.delta = DVec3::new(0., -0.5, 0.));
    let one = counts(&rig);
    rig.middle_click();
    assert!(counts(&rig).0 > one.0, "{}", rig.a.status);
    assert_eq!(rig.params().delta, first.delta);
}

/// Extrude repeats from its moved caps with the same distance.
#[test]
fn extrude_middle_click_extrudes_again() {
    let mut rig = Rig::new(Mode::Polygon);
    let first = rig.stepped(Tool::Extrude, |p| p.extent = DVec3::new(0., 0., 0.3));
    let one = counts(&rig);
    assert_ne!(one, (16, 9), "{}", rig.a.status);
    rig.middle_click();
    assert!(counts(&rig).0 > one.0, "{}", rig.a.status);
    assert_eq!(rig.params().extent, first.extent);
}

/// Smooth Shift keeps its own middle click, which already repeats it.
#[test]
fn smooth_shift_keeps_its_own_middle_click() {
    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::SmoothShift);
    assert!(
        !rig.a
            .creation_repeat_applies(PointerButton::Middle, Modifiers::NONE)
    );
}
