use mw_scene::{Body, Command, Editor, Input, Kind, Node, Scene, Simulation, Transform};

fn editor() -> Editor {
    Editor::new(Scene::new("Tide pools")).unwrap()
}
fn close(a: [f32; 3], b: [f32; 3]) {
    assert!(
        a.into_iter().zip(b).all(|(a, b)| (a - b).abs() < 0.001),
        "{a:?} != {b:?}"
    );
}

#[test]
fn transform_reparent_and_undo_are_consistent() {
    let mut e = editor();
    let parent = e.add(Kind::Group, "Boats", [2., 0., 1.]).unwrap();
    e.transform(
        parent,
        Transform {
            position: [2., 0., 1.],
            rotation: [0., 90., 0.],
            scale: [2.; 3],
        },
    )
    .unwrap();
    let child = e.add(Kind::Box, "Buoy", [1., 1., 0.]).unwrap();
    e.reparent(child, Some(parent), false).unwrap();
    let pose = e.scene().world_transform(child).unwrap();
    close(pose.position, [2., 2., -1.]);
    close(pose.scale, [2.; 3]);
    assert!(e.reparent(parent, Some(child), true).is_err());
    e.reparent(child, None, true).unwrap();
    close(
        e.scene().node(child).unwrap().transform.position,
        pose.position,
    );
    assert!(e.undo());
    assert_eq!(e.scene().node(child).unwrap().parent, Some(parent));
    assert!(e.redo());
    close(
        e.scene().world_transform(child).unwrap().position,
        pose.position,
    );
    let json = e.scene().to_json().unwrap();
    assert_eq!(&Scene::from_json(&json).unwrap(), e.scene());
    assert_eq!(
        Transform::at([0.22, 1.35, -1.35])
            .snapped(0.5)
            .unwrap()
            .position,
        [0., 1.5, -1.5]
    );
    assert!(Transform::default().snapped(0.).is_err());
}

#[test]
fn invalid_command_batch_has_no_partial_effect_and_cannot_rebind_pins() {
    let mut e = editor();
    let asset = "f".repeat(64);
    let hash = "a".repeat(64);
    let first = e.place("Rope", &asset, &hash, [1., 1., 1.]).unwrap();
    let before = e.scene().clone();
    let operations = vec![
        Command::Rename {
            id: first,
            name: "Sisal".into(),
        },
        Command::Place {
            name: "stale".into(),
            asset_id: asset.clone(),
            sha256: "b".repeat(64),
            position: [0.; 3],
        },
    ];
    assert!(e.apply_many(operations).is_err());
    assert_eq!(&before, e.scene());
    assert!(
        e.transform(first, Transform::at([f32::NAN, 0., 0.]))
            .is_err()
    );
    assert!(e.place("Maybe", &asset, "oops", [0.; 3]).is_err());
    e.duplicate(first, [1., 0., 0.]).unwrap();
    assert_eq!(e.scene().asset_ids(), vec![asset]);
    assert!(e.undo());
    let other = e.add(Kind::Group, "Another", [0.; 3]).unwrap();
    assert_eq!(other, 3, "undo must not reuse a stable ID");
    assert!(!e.redo());
    assert!(e.scene().node(first).is_some());
    assert!(Command::batch(r#"{"op":"remove","id":1,"bogus":true}"#).is_err());
}

#[test]
fn folders_hide_descendants_and_lock_prevents_removal() {
    let mut e = editor();
    let folder = e.add(Kind::Group, "Berth", [0.; 3]).unwrap();
    let part = e.add(Kind::Box, "Pier", [1., 1., -3.]).unwrap();
    e.reparent(part, Some(folder), true).unwrap();
    e.apply(Command::Visibility {
        id: folder,
        visible: false,
    })
    .unwrap();
    assert!(e.scene().overhead().unwrap().is_empty());
    e.apply(Command::Lock {
        id: folder,
        locked: true,
    })
    .unwrap();
    assert!(e.remove(part).is_err());
    assert!(
        e.apply(Command::Lock {
            id: part,
            locked: false
        })
        .is_err()
    );
    e.apply(Command::Lock {
        id: folder,
        locked: false,
    })
    .unwrap();
    e.apply(Command::Lock {
        id: part,
        locked: true,
    })
    .unwrap();
    assert!(e.remove(folder).is_err());
    e.undo();
    e.remove(folder).unwrap();
    assert!(e.scene().nodes.is_empty());
    assert!(e.undo());
    assert_eq!(e.scene().nodes.len(), 2);
}

#[test]
fn prefab_remaps_ids_with_out_of_order_children() {
    let mut e = editor();
    let child = e.add(Kind::Light, "Lantern", [0., 3., 1.]).unwrap();
    let root = e.add(Kind::Group, "Beacon", [6., 0., 4.]).unwrap();
    e.reparent(child, Some(root), false).unwrap();
    let copy = e.duplicate(root, [2., 0., 1.]).unwrap();
    let offspring = e
        .scene()
        .nodes
        .iter()
        .find(|n| n.parent == Some(copy))
        .unwrap();
    assert_ne!(offspring.id, child);
    close(
        e.scene().world_transform(offspring.id).unwrap().position,
        [8., 3., 6.],
    );
    let prefab = e.scene().prefab(root).unwrap();
    let mut other = editor();
    other.add(Kind::Spawn, "Start", [0.; 3]).unwrap();
    other
        .apply(Command::Instantiate {
            prefab,
            offset: [-1., 0., 0.],
        })
        .unwrap();
    close(
        other.scene().world_transform(2).unwrap().position,
        [5., 3., 5.],
    );
    assert!(other.undo());
    assert_eq!(other.scene().nodes.len(), 1);
    assert!(other.redo());
}

#[test]
fn serialized_history_validates_exact_preimages() {
    let mut e = editor();
    let batch = Command::batch(
        r#"[
       {"op":"add","kind":"box","name":"Test","position":[0,0,1]},
       {"op":"color","id":1,"color":[51,42,39,255]},
       {"op":"environment","gravity":[0,-2,0],"ground":false}
    ]"#,
    )
    .unwrap();
    e.apply_many(batch).unwrap();
    let scene = e.scene().clone();
    let history = e.history_json().unwrap();
    let mut resumed = Editor::resume(scene.clone(), &history).unwrap();
    assert!(resumed.undo());
    assert!(!resumed.can_undo());
    assert!(resumed.scene().ground);
    assert!(resumed.scene().nodes.is_empty());
    let mut revived =
        Editor::resume(resumed.scene().clone(), &resumed.history_json().unwrap()).unwrap();
    assert!(revived.redo());
    assert_eq!(revived.scene(), &scene);
    let mut stale = scene;
    stale.nodes[0].name = "Edited externally".into();
    assert!(Editor::resume(stale, &history).is_err());
}

#[test]
fn malformed_forests_and_impossible_transforms_are_refused() {
    let mut scene = Scene::new("Noise");
    scene.nodes.push(Node::new(1, Kind::Group, "A", [0.; 3]));
    scene.next_id = 3;
    scene.nodes.push(Node::new(1, Kind::Group, "B", [0.; 3]));
    assert!(scene.validate().is_err());
    scene.nodes[1].id = 2;
    scene.nodes[0].parent = Some(2);
    scene.nodes[1].parent = Some(1);
    assert!(scene.validate().is_err());
    scene.nodes[1].parent = Some(123);
    assert!(scene.validate().is_err());
    scene.nodes[1].parent = None;
    scene.nodes[1].transform.scale = [0.; 3];
    assert!(scene.validate().is_err());
    scene.nodes[1].transform.scale = [2., 1., 1.];
    scene.nodes[0].transform.rotation = [0., 45., 0.];
    assert!(
        scene.world_transform(1).is_err(),
        "shear must not be silently lost"
    );
    assert_eq!(scene.world_matrix(1).unwrap().len(), 16);
    scene.schema = 2;
    assert!(scene.validate().is_err());
}

#[test]
fn deep_project_is_resolved_without_recursing() {
    let mut scene = Scene::new("Deep");
    for id in 1..=8192 {
        let mut n = Node::new(id, Kind::Group, "Group", [1., 0., 0.]);
        n.parent = (id > 1).then_some(id - 1);
        scene.nodes.push(n);
    }
    scene.next_id = 8193;
    close(
        scene.world_transform(8192).unwrap().position,
        [8192., 0., 0.],
    );
}

#[test]
fn fixed_steps_drop_box_and_restore_parent_space_without_authoring() {
    let mut e = editor();
    let group = e.add(Kind::Group, "Deck", [2., 1., 0.]).unwrap();
    let body = e.add(Kind::Box, "Freight", [1., 4., 0.]).unwrap();
    e.reparent(body, Some(group), false).unwrap();
    let before = e.scene().clone();
    let mut sim = Simulation::new(&before).unwrap();
    for _ in 0..180 {
        sim.step(Input::default()).unwrap();
    }
    let snapshot = sim.snapshot().unwrap();
    let position = snapshot.world_transform(body).unwrap().position;
    assert!((position[1] - 0.5).abs() < 0.01, "{position:?}");
    assert!((snapshot.node(body).unwrap().transform.position[1] + 0.5).abs() < 0.01);
    assert_eq!(sim.tick(), 180);
    assert_eq!(e.scene(), &before);
    e.set_body(body, Body::None).unwrap();
    let mut sim = Simulation::new(e.scene()).unwrap();
    sim.step(Input::default()).unwrap();
    assert_eq!(&sim.snapshot().unwrap(), e.scene());
}

#[test]
fn collision_sensor_replay_and_jump_work_on_first_frame() {
    let mut e = editor();
    let spawn = e.add(Kind::Spawn, "Enter", [0.; 3]).unwrap();
    let goal = e.add(Kind::Objective, "Collect", [2., 0.5, 0.]).unwrap();
    let wall = e.add(Kind::Box, "Stop", [4., 1., 0.]).unwrap();
    e.set_body(wall, Body::Fixed).unwrap();
    let walk = Input {
        movement: [1., 0.],
        jump: false,
    };
    let replay = || {
        let mut s = Simulation::new(e.scene()).unwrap();
        assert_eq!(s.player_id(), Some(spawn));
        for _ in 0..120 {
            s.step(walk).unwrap();
        }
        assert_eq!(s.completed(), vec![goal]);
        s.snapshot().unwrap()
    };
    let finish = replay();
    assert_eq!(replay(), finish);
    let x = finish.node(spawn).unwrap().transform.position[0];
    assert!(x > 2.8 && x < 3.3, "wall should stop player, got x={x}");
    let mut s = Simulation::new(e.scene()).unwrap();
    assert!(s.grounded());
    s.step(Input {
        jump: true,
        ..Default::default()
    })
    .unwrap();
    for _ in 0..15 {
        s.step(Input::default()).unwrap();
    }
    assert!(
        s.snapshot()
            .unwrap()
            .node(spawn)
            .unwrap()
            .transform
            .position[1]
            > 0.9
    );
    assert!(!s.grounded());
    assert!(
        s.step(Input {
            movement: [f32::INFINITY, 0.],
            jump: false
        })
        .is_err()
    );
    assert_eq!(s.tick(), 16);
}

#[test]
fn hidden_nodes_and_incompatible_bodies_have_explicit_semantics() {
    let mut e = editor();
    let a = e.add(Kind::Box, "Moving parent", [0., 5., 0.]).unwrap();
    let b = e.add(Kind::Box, "Nested body", [1., 0., 0.]).unwrap();
    e.reparent(b, Some(a), false).unwrap();
    assert!(Simulation::new(e.scene()).is_err());
    e.apply(Command::Visibility {
        id: a,
        visible: false,
    })
    .unwrap();
    let mut s = Simulation::new(e.scene()).unwrap();
    s.step(Input::default()).unwrap();
    assert_eq!(&s.snapshot().unwrap(), e.scene());
}

#[test]
fn harbor_game_is_winnable_and_packed_deltas_match_world_positions() {
    let scene = Scene::harbor("Harbor Bells").unwrap();
    let mut game = Simulation::new(&scene).unwrap();
    let layout = scene.render_layout().unwrap();
    assert_eq!(layout.len(), scene.nodes.len() * Scene::STRIDE);
    for tick in 0..140 {
        game.step(Input {
            movement: [1., 0.],
            jump: tick == 110,
        })
        .unwrap();
        let rows = game.render_delta().unwrap();
        assert_eq!(rows.len(), Scene::STRIDE);
        close(
            rows[24..27].try_into().unwrap(),
            game.snapshot()
                .unwrap()
                .world_transform(1)
                .unwrap()
                .position,
        );
    }
    assert_eq!(game.completed(), vec![9, 10, 11]);
}

#[test]
fn world_space_drag_and_child_of_moving_body_keep_renderer_in_sync() {
    let mut e = editor();
    let group = e.add(Kind::Group, "Group", [1., 0., 0.]).unwrap();
    let body = e.add(Kind::Box, "Body", [2., 6., 2.]).unwrap();
    let lamp = e.add(Kind::Light, "Lamp", [0., 1., 0.]).unwrap();
    e.reparent(body, Some(group), false).unwrap();
    e.reparent(lamp, Some(body), false).unwrap();
    e.move_world(body, [3.45, 3.5, 1.7], 0.5).unwrap();
    close(
        e.scene().world_transform(body).unwrap().position,
        [3.5, 3.5, 1.5],
    );
    let mut s = Simulation::new(e.scene()).unwrap();
    for _ in 0..40 {
        s.step(Input::default()).unwrap();
    }
    let rows = s.render_delta().unwrap();
    assert_eq!(rows.len(), 2 * Scene::STRIDE);
    for row in rows.as_chunks::<{ Scene::STRIDE }>().0 {
        let id = e.scene().nodes[row[0] as usize].id;
        close(
            row[24..27].try_into().unwrap(),
            s.snapshot().unwrap().world_transform(id).unwrap().position,
        );
    }
}
