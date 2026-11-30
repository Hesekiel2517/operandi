//! Python Mesh Ops on the embedded interpreter (operandi-core
//! `meshop_python.rs`, meshop.rs here): scripts in a mesh stack, the
//! sandbox, errors with tracebacks, the time limit, the presets.
use super::*;
use operandi_core::Command;
use operandi_core::mesh_stack::OpStatus;
use operandi_core::mesh_stack_editor::OpRef;
use operandi_core::meshop_python::{self as py, PYTHON_MESHOP, PyOpValues};

/// An editor with a unit cube, active, and a Python Mesh Op on it.
fn cube_with_op() -> (Editor, OpRef) {
    install_meshop_engine();
    let mut e = Editor::default();
    operandi_core::command_line::run_line(&mut e, "mesh.new")
        .expect("mesh.new is headless")
        .expect("mesh.new");
    let item = e.scene.selection.item.expect("the new mesh is active");
    e.set_mesh_data(
        None,
        vec![
            [-0.5, -0.5, -0.5],
            [0.5, -0.5, -0.5],
            [0.5, 0.5, -0.5],
            [-0.5, 0.5, -0.5],
            [-0.5, -0.5, 0.5],
            [0.5, -0.5, 0.5],
            [0.5, 0.5, 0.5],
            [-0.5, 0.5, 0.5],
        ],
        Some(vec![
            vec![0, 3, 2, 1],
            vec![4, 5, 6, 7],
            vec![0, 1, 5, 4],
            vec![2, 3, 7, 6],
            vec![1, 2, 6, 5],
            vec![0, 4, 7, 3],
        ]),
    )
    .unwrap();
    e.dispatch(Command::MeshOpCreate(PYTHON_MESHOP.into()))
        .unwrap();
    let op = e.scene.item(item).unwrap().mesh_stack.as_ref().unwrap().ops[0].id;
    (e, OpRef { item, op })
}

/// Sets the op's code (approved unless `approve` is false) with the
/// channels its header declares.
fn set(e: &mut Editor, r: OpRef, code: &str, approve: bool) {
    let mut v = PyOpValues::default();
    py::add_declared(&mut v, code);
    v.code = code.into();
    if approve {
        v.trust = py::trust_token(code);
    }
    let serde_json::Value::Object(values) = v.to_value() else {
        unreachable!()
    };
    e.dispatch(Command::MeshOpSet { op: r, values }).unwrap();
}

/// The stack's result and the op's status.
fn evaluate(e: &Editor, r: OpRef) -> (operandi_core::Mesh, OpStatus) {
    let item = e.scene.item(r.item).unwrap();
    let ev = e.mesh_stack.current(&e.scene, item).unwrap();
    (ev.mesh.to_owned_value(), ev.statuses[0].clone())
}

fn failed(status: &OpStatus) -> &str {
    match status {
        OpStatus::Failed(why) => why,
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[test]
fn the_pyramid_preset_builds_a_closed_pyramid_facing_out() {
    let (mut e, r) = cube_with_op();
    set(&mut e, r, py::preset("Pyramid").unwrap().code, true);
    let (mesh, status) = evaluate(&e, r);
    assert!(matches!(status, OpStatus::Ok), "{status:?}");
    assert_eq!((mesh.vertices.len(), mesh.faces.len()), (5, 5));
    // Every polygon faces away from the middle (Newell normal).
    // The zero vector, without naming the vector type (glam isn't a
    // dependency here).
    let zero = mesh.vertices[0] * 0.0;
    let centre = mesh.vertices.iter().fold(zero, |a, b| a + *b) / 5.0;
    for f in mesh.faces.iter() {
        let pts: Vec<_> = f
            .vertices
            .iter()
            .map(|&i| mesh.vertices[i as usize])
            .collect();
        let mut n = zero;
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            n += a.cross(*b);
        }
        let mid = pts.iter().fold(zero, |a, b| a + *b) / pts.len() as f64;
        assert!(
            n.dot(mid - centre) > 0.0,
            "polygon {:?} faces in",
            f.vertices
        );
    }
    // Channels change the result.
    let mut v = PyOpValues::read(
        &e.scene
            .item(r.item)
            .unwrap()
            .mesh_stack
            .as_ref()
            .unwrap()
            .ops[0]
            .kind
            .values(),
    )
    .unwrap();
    v.channels
        .iter_mut()
        .find(|c| c.name == "sides")
        .unwrap()
        .value = 6.into();
    let serde_json::Value::Object(values) = v.to_value() else {
        unreachable!()
    };
    e.dispatch(Command::MeshOpSet { op: r, values }).unwrap();
    let (mesh, _) = evaluate(&e, r);
    assert_eq!((mesh.vertices.len(), mesh.faces.len()), (7, 7));
}

#[test]
fn an_unapproved_script_does_not_run_and_passes_the_input_through() {
    let (mut e, r) = cube_with_op();
    set(&mut e, r, py::preset("Pyramid").unwrap().code, false);
    let (mesh, status) = evaluate(&e, r);
    assert_eq!(failed(&status), py::NOT_APPROVED);
    assert_eq!(mesh.vertices.len(), 8, "the cube passes through");
}

#[test]
fn a_python_error_fails_the_op_with_its_traceback() {
    let (mut e, r) = cube_with_op();
    let code = "def run(mesh, channels):\n    x = 1\n    return mesh.points[99]\n";
    set(&mut e, r, code, true);
    let (mesh, status) = evaluate(&e, r);
    let why = failed(&status);
    assert!(why.contains("line 3"), "{why}");
    assert!(why.contains("return mesh.points[99]"), "{why}");
    assert!(why.contains("IndexError"), "{why}");
    assert_eq!(mesh.vertices.len(), 8);
    // A missing channel names the ones there are.
    set(
        &mut e,
        r,
        "def run(mesh, channels):\n    return channels['size']\n",
        true,
    );
    let why = failed(&evaluate(&e, r).1).to_owned();
    assert!(why.contains("no channel 'size'"), "{why}");
    // A wrong return type says what run must return.
    set(&mut e, r, "def run(mesh, channels):\n    return 5\n", true);
    let why = failed(&evaluate(&e, r).1).to_owned();
    assert!(why.contains("run must return a Mesh"), "{why}");
    // A polygon through a point that isn't there.
    set(
        &mut e,
        r,
        "def run(mesh, channels):\n    return Mesh([(0,0,0)], [[0, 1, 2]])\n",
        true,
    );
    let why = failed(&evaluate(&e, r).1).to_owned();
    assert!(why.contains("polygon 0 names point 1"), "{why}");
}

#[test]
fn the_sandbox_refuses_files_processes_and_dunders() {
    let (mut e, r) = cube_with_op();
    for (code, says) in [
        (
            "import os\ndef run(mesh, channels):\n    pass\n",
            "import 'os'",
        ),
        (
            "from subprocess import run as r\ndef run(mesh, channels):\n    pass\n",
            "subprocess",
        ),
        (
            "def run(mesh, channels):\n    open('/tmp/x', 'w')\n",
            "open() isn't available",
        ),
        (
            "def run(mesh, channels):\n    return ().__class__.__bases__\n",
            "double underscores",
        ),
        (
            "def run(mesh, channels):\n    eval('1')\n",
            "eval() isn't available",
        ),
        (
            "def run(mesh, channels):\n    return '{0.__class__}'.format(mesh)\n",
            "format templates",
        ),
        // A dynamic import is refused when it runs.
        (
            "def run(mesh, channels):\n    m = __import__\n",
            "double underscores",
        ),
    ] {
        let report = py::check(code).unwrap();
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.is_error() && i.message.contains(says)),
            "{code}: {:?}",
            report.issues
        );
        set(&mut e, r, code, true);
        let why = failed(&evaluate(&e, r).1).to_owned();
        assert!(why.contains(says), "{code}: {why}");
    }
    // Allowed modules import; the guard refuses others at run time too.
    let code =
        "import math, random, itertools, json\ndef run(mesh, channels):\n    print(math.pi)\n";
    assert!(py::check(code).unwrap().issues.is_empty());
    set(&mut e, r, code, true);
    let (_, status) = evaluate(&e, r);
    match status {
        OpStatus::Noted(notes) => assert!(notes[0].text.starts_with("Printed: 3.14"), "{notes:?}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_script_without_run_or_with_bad_syntax_is_refused_by_the_check() {
    let r = py::check("x = 1\n").unwrap();
    assert!(
        r.issues
            .iter()
            .any(|i| i.message.contains("defines no run")),
        "{r:?}"
    );
    let r = py::check("def run(mesh, channels)\n    pass\n").unwrap();
    assert_eq!(r.issues[0].line, Some(1));
    assert!(r.issues[0].message.starts_with("syntax error"), "{r:?}");
    let r = py::check("def run(mesh):\n    pass\n").unwrap();
    assert!(
        r.issues.iter().any(|i| i.message.contains("two arguments")),
        "{r:?}"
    );
    // The channels a script reads are found.
    let r =
        py::check("def run(mesh, channels):\n    a = channels['size'] + channels.get('gap', 0)\n")
            .unwrap();
    assert_eq!(r.channels_used, ["size", "gap"]);
}

#[test]
fn a_script_that_loops_for_ever_is_stopped() {
    let (mut e, r) = cube_with_op();
    meshop::set_time_limit(std::time::Duration::from_millis(500));
    set(
        &mut e,
        r,
        "def run(mesh, channels):\n    while True:\n        pass\n",
        true,
    );
    let (mesh, status) = evaluate(&e, r);
    meshop::set_time_limit(std::time::Duration::from_secs(10));
    assert!(failed(&status).contains("ran too long"), "{status:?}");
    assert_eq!(mesh.vertices.len(), 8);
    // The thread is free again for the next script.
    set(&mut e, r, py::preset("Pyramid").unwrap().code, true);
    assert!(matches!(evaluate(&e, r).1, OpStatus::Ok));
}

#[test]
fn a_deformer_keeps_the_polygons_and_their_materials() {
    let (mut e, r) = cube_with_op();
    let before = e.scene.item(r.item).unwrap().mesh.open().clone();
    set(&mut e, r, py::preset("Jitter").unwrap().code, true);
    let (mesh, status) = evaluate(&e, r);
    assert!(matches!(status, OpStatus::Ok), "{status:?}");
    assert_eq!(mesh.faces, before.faces);
    assert_ne!(mesh.vertices, before.vertices);
    let moved = mesh
        .vertices
        .iter()
        .zip(&before.vertices)
        .map(|(a, b)| (*a - *b).abs().max_element())
        .fold(0.0, f64::max);
    assert!(moved <= 0.02 + 1e-12, "{moved}");
}

#[test]
fn every_preset_passes_the_check_and_runs_on_a_cube() {
    let (mut e, r) = cube_with_op();
    for p in py::presets() {
        let report = py::check(p.code).unwrap();
        assert!(report.issues.is_empty(), "{}: {:?}", p.name, report.issues);
        // Every channel it reads is declared.
        let (declared, _) = py::declared_channels(p.code);
        for used in &report.channels_used {
            assert!(
                declared.iter().any(|d| &d.name == used),
                "{}: {used} isn't declared",
                p.name
            );
        }
        set(&mut e, r, p.code, true);
        let (mesh, status) = evaluate(&e, r);
        assert!(matches!(status, OpStatus::Ok), "{}: {status:?}", p.name);
        assert!(!mesh.faces.is_empty(), "{}", p.name);
    }
    // Fish Scales: 4 rows of 4 and 5 staggered, on each of 6 quads, plus the cube.
    set(&mut e, r, py::preset("Fish Scales").unwrap().code, true);
    let (mesh, _) = evaluate(&e, r);
    assert_eq!(mesh.faces.len(), 6 + 6 * (4 + 5 + 4 + 5));
    assert!(mesh.faces.iter().any(|f| f.material == "Scales"));
}

#[test]
fn the_wave_preset_follows_the_scene_time() {
    let (mut e, r) = cube_with_op();
    set(&mut e, r, py::preset("Wave").unwrap().code, true);
    let (at0, _) = evaluate(&e, r);
    e.scene.time.current = operandi_core::time_tick::Tick::from_seconds(0.25);
    let (later, status) = evaluate(&e, r);
    assert!(matches!(status, OpStatus::Ok), "{status:?}");
    assert_ne!(at0.vertices, later.vertices);
}
