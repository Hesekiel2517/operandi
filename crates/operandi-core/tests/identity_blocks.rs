//! Big-scene speed, fix 1: a command on a scene of many meshes numbers their
//! identities as blocks and builds lists only for what it reads.
use glam::DVec3;
use operandi_core::*;

/// `count` items showing one shared box mesh, like an imported scene of
/// instances.
fn crowd(count: usize) -> Editor {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    let mesh: Shared<Mesh> = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 0).unwrap().into();
    let template = e.scene.items[0].clone();
    e.scene.items.clear();
    for k in 0..count {
        let mut item = template.clone();
        item.id = k as u64 + 1;
        item.name = format!("Copy {k}");
        item.mesh = MeshSlot::new(mesh.clone());
        e.scene.items.push(item);
    }
    e.scene.next_id = count as u64 + 1;
    e.scene.selection = Selection {
        item: Some(1),
        ..Default::default()
    };
    e
}

#[test]
fn a_first_command_builds_no_identity_lists() {
    let mut e = crowd(200);
    let before = e.identities.next_id().unwrap();
    e.dispatch(Command::Mode(Mode::Item)).unwrap();
    let ids = &e.identities.current.meshes;
    assert_eq!(ids.len(), 200);
    assert!(
        ids.values().all(|ids| !ids.is_built()),
        "no mesh's lists were built"
    );
    // Numbered as 200 bootstraps would be: points, polygons, corners, edges.
    let mesh = &e.scene.items[0].mesh;
    let corners: usize = mesh.faces.iter().map(|f| f.vertices.len()).sum();
    let per = (mesh.vertices.len() + mesh.faces.len() + corners + mesh.edges().len()) as u64;
    assert_eq!(e.identities.next_id().unwrap() - before, 200 * per);
}

#[test]
fn reading_one_mesh_builds_only_its_lists() {
    let mut e = crowd(50);
    e.dispatch(Command::Mode(Mode::Polygon)).unwrap();
    let view = e.read_mesh(7).unwrap();
    assert_eq!(view.identities.faces.len(), view.mesh.faces.len());
    let built: Vec<u64> = e
        .identities
        .current
        .meshes
        .iter()
        .filter(|(_, ids)| ids.is_built())
        .map(|(&id, _)| id)
        .collect();
    assert_eq!(built, vec![7]);
}

#[test]
fn blocks_build_the_same_identities_as_before() {
    // The same IDs the full numbering gives, for every mesh.
    let mut e = crowd(3);
    e.synchronize_identities().unwrap();
    for (id, ids) in &e.identities.current.meshes {
        let scope = ids.scope();
        let first = ids.vertices[0].0;
        let mut next = first;
        let fresh =
            MeshIdentity::bootstrap(e.scene.item(*id).unwrap().mesh.shared(), scope, &mut next)
                .unwrap();
        assert_eq!(**ids, fresh, "item {id}");
    }
}
