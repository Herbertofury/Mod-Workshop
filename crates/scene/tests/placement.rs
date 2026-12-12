use mw_scene::*;

#[test]
fn decimal_json_commands_accept_desktop_feature_unification() -> Result<()> {
    let mut e = Editor::new(Scene::new("Decimals"))?;
    e.apply_many(Command::batch(
        r#"[
        {"op":"add","name":"Origin","kind":"terrain","position":[0,-0.10,0]},
        {"op":"relocate","id":1,"xz":[2.5e-1,-0.7500],"grid":0.25,"surface":false}
    ]"#,
    )?)?;
    point(pose(e.scene(), 1), [0.25, -0.1, -0.75]);
    e.apply_many(Command::batch(
        r#"{"op":"velocity","id":1,"velocity":[0.125,0,-1.50]}"#,
    )?)?;
    assert_eq!(e.scene().node(1).unwrap().velocity, [0.125, 0., -1.5]);
    assert!(Command::batch(r#"{"op":"velocity","id":1,"velocity":[0.25,0,0],"id":2}"#).is_err());
    assert!(Command::batch(r#"{"op":"velocity","id":1,"velocity":[0.25,0,0],"other":1}"#).is_err());
    Ok(())
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.0001, "expected {b}, got {a}");
}
fn point(a: Vec3, b: Vec3) {
    for (left, right) in a.into_iter().zip(b) {
        close(left, right);
    }
}
fn pose(scene: &Scene, id: Id) -> Vec3 {
    scene.world_transform(id).unwrap().position
}
fn moving() -> Timeline {
    Timeline {
        looping: false,
        interpolation: Interpolation::Linear,
        keys: vec![
            Keyframe {
                frame: 0,
                transform: Transform::at([1., 0., 0.]),
            },
            Keyframe {
                frame: 60,
                transform: Transform::at([4., 0., 0.]),
            },
        ],
    }
}

#[test]
fn layout_is_stable_for_unordered_trees_and_applies_ancestors() -> Result<()> {
    let mut s = Scene::new("Outliner");
    let mut root = Node::new(5, Kind::Group, "Parent", [2., 0., 3.]);
    root.transform.rotation[1] = 90.;
    root.transform.scale = [2., 1., 3.];
    root.visible = false;
    root.locked = true;
    let mut child = Node::new(2, Kind::Group, "Child", [1., 0., 0.]);
    child.parent = Some(5);
    let mut grand = Node::new(3, Kind::Box, "Box", [0., 2., 0.]);
    grand.parent = Some(2);
    let other = Node::new(1, Kind::Light, "Other", [0.; 3]);
    s.nodes = vec![grand, other, child, root];
    s.next_id = 6;
    let rows = s.layout()?;
    assert_eq!(
        rows.iter()
            .map(|r| (r.id, r.index, r.depth))
            .collect::<Vec<_>>(),
        [(1, 1, 0), (5, 3, 0), (2, 2, 1), (3, 0, 2)]
    );
    assert!(rows[0].visible && !rows[0].locked);
    assert!(rows[1..].iter().all(|r| !r.visible && r.locked));
    point(rows[3].center, [2., 2., 1.]);
    point(rows[3].size, [3., 1., 2.]);
    s.nodes[3].parent = Some(2);
    assert!(s.layout().is_err());
    Ok(())
}

#[test]
fn deep_source_hierarchy_needs_no_recursive_walk() -> Result<()> {
    let mut s = Scene::new("Deep");
    for i in (1..=3000).rev() {
        let mut n = Node::new(i, Kind::Group, "Nested", [0.; 3]);
        n.parent = (i > 1).then_some(i - 1);
        s.nodes.push(n);
    }
    s.next_id = 3001;
    let rows = s.layout()?;
    assert_eq!(rows.last().unwrap().depth, 2999);
    let mut e = Editor::new(s)?;
    let group = e.group(&[3000, 1], "Root")?;
    let rows = e.scene().layout()?;
    assert_eq!(rows[0].id, group);
    assert_eq!(rows.last().unwrap().depth, 3000);
    Ok(())
}

#[test]
fn oriented_hits_exclude_hidden_and_preserve_ground_semantics() -> Result<()> {
    let mut s = Scene::new("Support");
    let mut shelf = Node::new(1, Kind::Box, "Ramp", [0., 2., 0.]);
    shelf.transform.scale = [4., 1., 2.];
    shelf.transform.rotation[2] = 45.;
    let mut high = Node::new(2, Kind::Box, "Hidden", [0., 10., 0.]);
    high.visible = false;
    s.nodes = vec![shelf, high];
    s.next_id = 3;
    let hit = s.surface_at([0., 0.])?.unwrap();
    assert_eq!(hit.id, Some(1));
    let h = std::f32::consts::FRAC_1_SQRT_2;
    close(hit.height, 2. + h);
    point(hit.normal, [-h, h, 0.]);
    close(s.surface_at([0.5, 0.])?.unwrap().height, 2.5 + h);
    s.nodes[0].transform.rotation = [0., 45., 0.];
    assert_eq!(s.surface_at([2., 2.])?.unwrap().id, None);
    s.ground = false;
    assert_eq!(s.surface_at([2., 2.])?, None);
    assert!(s.surface_at([f32::INFINITY, 0.]).is_err());
    Ok(())
}

#[test]
fn curved_support_matches_the_declared_physics_shape() -> Result<()> {
    let mut s = Scene::new("Curves");
    let mut globe = Node::new(1, Kind::Box, "Globe", [0., 1., 0.]);
    globe.transform.scale = [2.; 3];
    s.nodes.push(globe);
    s.next_id = 2;
    for (shape, top, rise) in [
        (Collider::Sphere, 1.8, 2.),
        (Collider::Capsule, 1.8, 2.),
        (Collider::Cylinder, 2., 2.),
    ] {
        s.nodes[0].components.collider = Some(shape);
        let side = s.surface_at([0.6, 0.])?.unwrap();
        close(side.height, top);
        close(s.surface_at([0., 0.])?.unwrap().height, rise);
        if shape == Collider::Sphere {
            point(side.normal, [0.6, 0.8, 0.]);
        }
        assert_eq!(s.surface_at([0.9, 0.9])?.unwrap().id, None);
    }
    Ok(())
}

#[test]
fn verified_drop_handles_rotation_and_local_parent_space() -> Result<()> {
    let mut e = Editor::new(Scene::new("Placement"))?;
    let base = e.add(Kind::Terrain, "Ground", [0., 0.9, 0.])?;
    let parent = e.add(Kind::Group, "Set", [1., 3., -2.])?;
    e.transform(
        parent,
        Transform {
            position: [1., 3., -2.],
            rotation: [0., 90., 0.],
            scale: [2.; 3],
        },
    )?;
    let p = Placement {
        xz: [0.49, -0.61],
        grid: 0.25,
        elevation: 0.125,
        yaw: 30.,
        parent: Some(parent),
        scale: [2., 3., 4.],
        ..Default::default()
    };
    let preview = e.scene().placement_transform(p)?;
    let id = e.place_at("Linked", &"a".repeat(64), &"b".repeat(64), p)?;
    let n = e.scene().node(id).unwrap();
    assert_eq!(n.transform, preview);
    assert_eq!(n.body, Body::Fixed);
    assert_eq!(n.parent, Some(parent));
    let world = e.scene().world_transform(id)?;
    point(world.position, [0.5, 2.625, -0.5]);
    point(world.scale, p.scale);
    close(world.rotation[1], 30.);
    assert_eq!(e.scene().surface_at([0.5, -0.5])?.unwrap().id, Some(id));
    e.relocate(id, [0.5, -0.5], 0., true)?;
    point(pose(e.scene(), id), [0.5, 2.5, -0.5]);
    e.relocate(id, [4.89, -4.89], 1., false)?;
    point(pose(e.scene(), id), [5., 2.5, -5.]);
    assert_eq!(e.scene().surface_at([0.5, -0.5])?.unwrap().id, Some(base));
    assert!(e.undo());
    assert!(e.undo());
    point(pose(e.scene(), id), world.position);
    assert!(e.undo());
    assert!(e.scene().node(id).is_none());
    assert!(e.redo());
    assert_eq!(e.scene().node(id).unwrap().transform, preview);
    Ok(())
}

#[test]
fn relocation_preserves_keys_and_supports_group_bases() -> Result<()> {
    let mut e = Editor::new(Scene::new("Move"))?;
    let id = e.add(Kind::Box, "Animated", [1., 0., 0.])?;
    e.set_body(id, Body::Fixed)?;
    e.apply(Command::Configure {
        id,
        components: Components {
            timeline: Some(moving()),
            ..Default::default()
        },
    })?;
    e.relocate(id, [2., -1.], 0., true)?;
    let keys = &e
        .scene()
        .node(id)
        .unwrap()
        .components
        .timeline
        .as_ref()
        .unwrap()
        .keys;
    point(keys[0].transform.position, [2., 0.5, -1.]);
    point(keys[1].transform.position, [5., 0.5, -1.]);
    let low = e.add(Kind::Box, "Low", [2., -2.5, -1.])?;
    let group = e.group(&[id, low], "Pair")?;
    e.relocate(group, [2., -1.], 0., true)?;
    point(pose(e.scene(), low), [2., 0.5, -1.]);
    point(pose(e.scene(), id), [2., 3.5, -1.]);
    let mut play = Simulation::new(e.scene())?;
    for _ in 0..60 {
        play.step(Input::default())?;
    }
    point(pose(&play.snapshot()?, id), [5., 3.5, -1.]);
    Ok(())
}

#[test]
fn grouping_is_atomic_and_retains_branch_structure_and_poses() -> Result<()> {
    let mut e = Editor::new(Scene::new("Group"))?;
    let a = e.add(Kind::Group, "A", [4., 0., -8.])?;
    let b = e.add(Kind::Group, "B", [-4., 2., 0.])?;
    let c = e.add(Kind::Light, "C", [1., 2., 3.])?;
    let d = e.add(Kind::Light, "D", [0., 2., 3.])?;
    let e1 = e.add(Kind::Light, "E", [5., 4., 6.])?;
    e.reparent(c, Some(a), false)?;
    e.reparent(d, Some(b), false)?;
    e.reparent(e1, Some(a), false)?;
    let before = e.scene().clone();
    let together = e.group(&[e1, c], "Lights")?;
    assert_eq!(e.scene().node(together).unwrap().parent, Some(a));
    let both = e.group(&[c, d, together], "Across parents")?;
    assert_eq!(e.scene().node(c).unwrap().parent, Some(together));
    assert_eq!(e.scene().node(d).unwrap().parent, Some(both));
    for id in [a, b, c, d, e1] {
        point(pose(e.scene(), id), pose(&before, id));
    }
    let mut recovered = Editor::resume(e.scene().clone(), &e.history_json()?)?;
    assert!(recovered.undo());
    assert!(recovered.undo());
    assert_eq!(recovered.scene().nodes, before.nodes);
    assert!(recovered.redo());
    assert!(recovered.redo());
    assert_eq!(recovered.scene(), e.scene());
    Ok(())
}

#[test]
fn invalid_drops_and_locked_descendants_leave_history_untouched() -> Result<()> {
    let mut e = Editor::new(Scene::new("Checks"))?;
    let parent = e.add(Kind::Group, "Root", [0.; 3])?;
    let child = e.add(Kind::Box, "Child", [0.; 3])?;
    e.reparent(child, Some(parent), true)?;
    e.apply(Command::Lock {
        id: child,
        locked: true,
    })?;
    let before = e.scene().clone();
    let history = e.history_json()?;
    for ids in [
        vec![],
        vec![child],
        vec![parent],
        vec![parent, parent],
        vec![999],
    ] {
        assert!(e.group(&ids, "Bad").is_err());
    }
    assert!(e.relocate(parent, [2., 0.], 0., false).is_err());
    for p in [
        Placement {
            parent: Some(child),
            ..Default::default()
        },
        Placement {
            parent: Some(100),
            ..Default::default()
        },
        Placement {
            xz: [f32::MAX, 0.],
            grid: f32::MIN_POSITIVE,
            ..Default::default()
        },
        Placement {
            grid: -1.,
            ..Default::default()
        },
        Placement {
            grid: f32::NAN,
            ..Default::default()
        },
        Placement {
            yaw: f32::INFINITY,
            ..Default::default()
        },
        Placement {
            scale: [1., 0., 1.],
            ..Default::default()
        },
    ] {
        assert!(
            e.place_at("Bad", &"a".repeat(64), &"b".repeat(64), p)
                .is_err()
        );
    }
    assert!(
        e.place_at("Missing ID", "bad", "bad", Placement::default())
            .is_err()
    );
    assert_eq!(e.scene(), &before);
    assert_eq!(e.history_json()?, history);
    Ok(())
}

#[test]
fn command_batch_is_shared_and_rolls_back_on_failure() -> Result<()> {
    let mut e = Editor::new(Scene::new("Batch"))?;
    let data = serde_json::json!([
        {"op":"place_at","asset_id":"1".repeat(64),"sha256":"2".repeat(64),"name":"Chest",
         "placement":{"xz":[0.4,1.2],"surface":false,"elevation":2.0}},
        {"op":"relocate","id":1,"xz":[0.1,0.3],"grid":0.5,"surface":false},
        {"op":"group","ids":[1],"name":"Inventory"}
    ]);
    let batch = Command::batch(&data.to_string())?;
    let mut invalid = batch.clone();
    invalid.push(Command::Remove { id: 99 });
    assert!(e.apply_many(invalid).is_err());
    assert!(e.scene().nodes.is_empty());
    assert_eq!(e.scene().next_id, 1);
    assert!(!e.can_undo());
    e.apply_many(batch)?;
    point(pose(e.scene(), 1), [0., 2., 0.5]);
    assert_eq!(e.scene().node(1).unwrap().parent, Some(2));
    assert!(e.undo());
    assert!(e.scene().nodes.is_empty());
    Ok(())
}

#[test]
fn ungroup_keeps_local_keys_and_transformed_children() -> Result<()> {
    let mut e = Editor::new(Scene::new("Dissolve"))?;
    let a = e.add(Kind::Box, "Mover", [1., 0., 0.])?;
    e.set_body(a, Body::Fixed)?;
    e.apply(Command::Configure {
        id: a,
        components: Components {
            timeline: Some(moving()),
            ..Default::default()
        },
    })?;
    let b = e.add(Kind::Box, "Still", [3., 0., 0.])?;
    let group = e.group(&[a, b], "Group")?;
    e.transform(
        group,
        Transform {
            position: [10., 4., 5.],
            rotation: [0., 90., 0.],
            scale: [2.; 3],
        },
    )?;
    let grouped = e.scene().clone();
    e.ungroup(group)?;
    assert!(e.scene().node(group).is_none());
    assert_eq!(e.scene().node(a).unwrap().parent, None);
    for child in [a, b] {
        point(pose(e.scene(), child), pose(&grouped, child));
    }
    let mut old = Simulation::new(&grouped)?;
    let mut new = Simulation::new(e.scene())?;
    for _ in 0..60 {
        old.step(Input::default())?;
        new.step(Input::default())?;
    }
    point(pose(&old.snapshot()?, a), pose(&new.snapshot()?, a));
    assert!(e.undo());
    assert_eq!(e.scene(), &grouped);
    e.apply(Command::Lock {
        id: b,
        locked: true,
    })?;
    assert!(e.ungroup(group).is_err());
    Ok(())
}

#[test]
fn arrangement_honors_world_space_and_different_object_sizes() -> Result<()> {
    let mut e = Editor::new(Scene::new("Layout"))?;
    let parent = e.add(Kind::Group, "Sideways", [0.; 3])?;
    e.transform(
        parent,
        Transform {
            rotation: [0., 90., 0.],
            ..Default::default()
        },
    )?;
    let a = e.add(Kind::Box, "A", [0., 2., 0.])?;
    let b = e.add(Kind::Box, "B", [1., -2., 0.])?;
    let c = e.add(Kind::Box, "C", [10., 4., 0.])?;
    e.transform(
        c,
        Transform {
            position: [10., 4., 0.],
            scale: [3., 1., 1.],
            ..Default::default()
        },
    )?;
    e.reparent(b, Some(parent), true)?;
    let original = e.scene().clone();
    let ids = [c, b, a];
    e.arrange(&ids, Axis::X, Arrangement::EqualGaps)?;
    point(pose(e.scene(), b), [4.5, -2., 0.]);
    e.arrange(&ids, Axis::X, Arrangement::Distribute)?;
    point(pose(e.scene(), b), [5., -2., 0.]);
    e.arrange(&ids, Axis::Y, Arrangement::Align { anchor: a })?;
    for id in ids {
        close(pose(e.scene(), id)[1], 2.);
    }
    for _ in 0..3 {
        assert!(e.undo());
    }
    assert_eq!(e.scene(), &original);
    assert!(
        e.arrange(&[parent, b], Axis::X, Arrangement::EqualGaps)
            .is_err()
    );
    assert!(
        e.arrange(&ids, Axis::X, Arrangement::Align { anchor: parent })
            .is_err()
    );
    assert!(e.arrange(&ids, Axis::Z, Arrangement::EqualGaps).is_err());
    assert_eq!(e.scene(), &original);
    Ok(())
}
