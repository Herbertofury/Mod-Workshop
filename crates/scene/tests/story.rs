use mw_scene::*;
fn track(to: Vec3) -> Timeline {
    Timeline {
        looping: true,
        interpolation: Interpolation::Linear,
        keys: vec![Keyframe {
            frame: 60,
            transform: Transform::at(to),
        }],
    }
}
fn configure(id: Id, components: Components) -> Command {
    Command::Configure { id, components }
}
#[test]
fn dynamic_shapes_and_legacy_maps_keep_identity() -> Result<()> {
    let mut e = Editor::new(Scene::new("Studio"))?;
    let id = e.add(Kind::Box, "Ball", [0., 3., 0.])?;
    let legacy = e.scene().to_json()?;
    assert!(!legacy.contains("components"));
    for collider in [
        Collider::Sphere,
        Collider::Cylinder,
        Collider::Capsule,
        Collider::Box,
    ] {
        e.apply(configure(
            id,
            Components {
                collider: Some(collider),
                ..Default::default()
            },
        ))?;
        let mut sim = Simulation::new(e.scene())?;
        for _ in 0..100 {
            sim.step(Input::default())?;
        }
        let y = sim.snapshot()?.node(id).unwrap().transform.position[1];
        assert!((0.46..0.55).contains(&y), "{collider:?} {y}");
        assert!(e.undo());
        assert_eq!(e.scene().to_json()?, legacy);
    }
    Ok(())
}
#[test]
fn scrubbing_and_playback_update_children_and_rapier_together() -> Result<()> {
    let mut e = Editor::new(Scene::new("Delivery"))?;
    let actor = e.add(Kind::Spawn, "Player", [0.; 3])?;
    let group = e.add(Kind::Group, "Moving route", [-3., 0., 0.])?;
    let bell = e.add(Kind::Objective, "Delivery", [0., 1., 0.])?;
    e.reparent(bell, Some(group), false)?;
    let mut timeline = track([3., 0., 0.]);
    e.apply(configure(
        group,
        Components {
            timeline: Some(timeline.clone()),
            ..Default::default()
        },
    ))?;
    let raw = e.scene().to_json()?;
    let scene = Scene::from_json(&raw)?;
    let row = Scene::STRIDE * 2;
    assert_eq!(scene.preview_frame(0)?[row + 24], -3.);
    assert_eq!(scene.preview_frame(30)?[row + 24], 0.);
    assert_eq!(scene.preview_frame(60)?[row + 24], 3.);
    let mut sim = Simulation::new(&scene)?;
    assert_eq!(sim.player_id(), Some(actor));
    for tick in 1..=60 {
        sim.step(Input::default())?;
        let sample = sim.snapshot()?;
        let pos = sample.world_transform(bell)?.position;
        assert!((pos[0] - (-3. + (tick % 60) as f32 * 0.1)).abs() < 1e-4);
        let delta = sim.render_delta()?;
        let child = delta
            .as_chunks::<{ Scene::STRIDE }>()
            .0
            .iter()
            .find(|r| r[0] == 2.)
            .unwrap();
        assert_eq!(child[24], pos[0]);
        if tick == 10 {
            assert!(sim.completed().is_empty())
        }
        if tick == 30 {
            assert_eq!(sim.completed(), vec![bell]);
        }
    }
    assert_eq!(scene.to_json()?, raw);
    timeline.interpolation = Interpolation::Smooth;
    let c = Transform::at([0.; 3]);
    assert!(timeline.sample(c, 15, true).position[0] < 0.75);
    timeline.interpolation = Interpolation::Step;
    assert_eq!(timeline.sample(c, 59, true), c);
    timeline.looping = false;
    assert_eq!(timeline.sample(c, 600, true).position[0], 3.);
    Ok(())
}
#[test]
fn invalid_components_are_transactional_and_materials_survive_prefabs() -> Result<()> {
    let mut e = Editor::new(Scene::new("Studio"))?;
    let id = e.place("Windmill", &"a".repeat(64), &"b".repeat(64), [0.; 3])?;
    let mut c = Components {
        material: Some(Material {
            tint: [174, 220, 243],
            metallic: 0.2,
            roughness: 0.35,
            opacity: 0.9,
            emissive: [0; 3],
        }),
        clip: Some(Clip {
            name: "Spin".into(),
            rate: 0.5,
            offset: 0.1,
            looping: true,
        }),
        particles: Some(Particles::Fireflies),
        timeline: Some(track([0., 1., 0.])),
        ..Default::default()
    };
    e.apply(configure(id, c.clone()))?;
    let copy = e.duplicate(id, [1., 0., 0.])?;
    assert_eq!(e.scene().node(copy).unwrap().components.clip, c.clip);
    assert_eq!(e.scene().asset_ids().len(), 1);
    let old = e.scene().clone();
    assert!(e.set_body(id, Body::Dynamic).is_err());
    let keys = &mut c.timeline.as_mut().unwrap().keys;
    keys.push(keys[0]);
    assert!(e.apply(configure(id, c.clone())).is_err());
    c.timeline = None;
    c.material.as_mut().unwrap().roughness = f32::NAN;
    assert!(e.apply(configure(id, c)).is_err());
    assert_eq!(e.scene(), &old);
    assert!(e.undo());
    assert!(e.redo());
    assert_eq!(e.scene(), &old);
    Ok(())
}

#[test]
fn keyframes_follow_the_prefab_and_reparent_keep_world() -> Result<()> {
    let mut e = Editor::new(Scene::new("Floater"))?;
    let parent = e.add(Kind::Group, "Island", [35., 2., 0.])?;
    let id = e.add(Kind::Light, "Moving light", [0.; 3])?;
    e.apply(configure(
        id,
        Components {
            timeline: Some(track([2., 0., 0.])),
            ..Default::default()
        },
    ))?;
    e.reparent(id, Some(parent), true)?;
    assert_eq!(e.scene().preview_frame(30)?[Scene::STRIDE + 24], 1.);
    assert_eq!(e.scene().prefab(id)?.preview_frame(30)?[24], 1.);
    let copy = e.duplicate(id, [-10., 0., 0.])?;
    assert_eq!(e.scene().preview_frame(30)?[Scene::STRIDE * 2 + 24], -9.);
    e.reparent(copy, None, true)?;
    assert_eq!(e.scene().preview_frame(30)?[Scene::STRIDE * 2 + 24], -9.);
    Ok(())
}

#[test]
fn seeded_terrain_brush_transactions_and_bounds() -> Result<()> {
    let grid = Grid {
        pattern: Pattern::Island,
        origin: [2., 0., 2.],
        width: 7,
        depth: 7,
        step: 1.,
        height: 1.5,
        seed: 789,
    };
    let mut e = Editor::new(Scene::new("Map"))?;
    e.apply(Command::Generate { grid: grid.clone() })?;
    let first = e.scene().clone();
    assert_eq!(first.nodes, grid.generate()?.nodes);
    assert_eq!(first.nodes.len(), 50);
    assert_eq!(first.nodes[0].components.grid.as_ref(), Some(&grid));
    assert!(e.undo());
    assert!(e.scene().nodes.is_empty());
    assert!(e.redo());
    e.apply(Command::Lock {
        id: 3,
        locked: true,
    })?;
    e.apply(Command::Sculpt {
        id: 2,
        radius: 1.25,
        delta: 0.5,
        flatten: false,
    })?;
    assert_eq!(
        e.scene().node(3).unwrap().transform,
        first.node(3).unwrap().transform
    );
    assert!(e.scene().node(3).unwrap().locked);
    assert_ne!(e.scene().node(9), first.node(9));
    let a = first.node(2).unwrap().transform;
    let b = e.scene().node(2).unwrap().transform;
    assert!((a.scale[1] + 0.5 - b.scale[1]).abs() < 1e-6);
    assert!((a.position[1] + 0.25 - b.position[1]).abs() < 1e-6);
    assert!(e.undo());
    assert!(e.undo());
    assert_eq!(e.scene(), &first);
    let maze = Grid {
        pattern: Pattern::Labyrinth,
        ..grid
    };
    let two = Grid {
        seed: 454,
        ..maze.clone()
    };
    assert_ne!(maze.generate()?.nodes[1..], two.generate()?.nodes[1..]);
    assert!(Grid { width: 32, ..two }.generate().is_err());
    assert!(Grid { width: 6, ..maze }.generate().is_err());
    let mut sim = Simulation::new(e.scene())?;
    sim.step(Input::default())?;
    Ok(())
}

#[test]
fn an_interaction_opens_a_real_collider_and_prefabs_remap_targets() -> Result<()> {
    let mut e = Editor::new(Scene::new("Lift gate"))?;
    let player = e.add(Kind::Spawn, "Player", [0.; 3])?;
    let group = e.add(Kind::Group, "Gate", [0.; 3])?;
    let npc = e.add(Kind::Npc, "Guide", [0., 0., 0.6])?;
    let gate = e.add(Kind::Box, "Gate", [1.5, 0.75, 0.])?;
    e.set_body(gate, Body::Fixed)?;
    e.transform(
        gate,
        Transform {
            position: [1.5, 0.75, 0.],
            scale: [0.5, 1.5, 4.],
            ..Transform::default()
        },
    )?;
    for id in [npc, gate] {
        e.reparent(id, Some(group), true)?
    }
    let link = Interaction {
        when: When::Use,
        action: Action::Toggle,
        target: Some(gate),
        radius: 2.,
        message: "Gate changed.".into(),
    };
    let set = |rule| Components {
        interaction: Some(rule),
        ..Default::default()
    };
    e.apply(configure(npc, set(link.clone())))?;
    let saved = e.scene().clone();
    assert!(
        e.apply(configure(
            npc,
            set(Interaction {
                target: Some(npc),
                ..link.clone()
            })
        ))
        .is_err()
    );
    assert!(e.remove(gate).is_err());
    let mut sim = Simulation::new(e.scene())?;
    let walk = Input {
        movement: [1., 0.],
        jump: false,
    };
    for _ in 0..30 {
        sim.step(walk)?
    }
    assert!(sim.snapshot()?.node(player).unwrap().transform.position[0] < 1.0);
    assert_eq!(sim.prompt(), Some(npc));
    sim.step_action(walk, true)?;
    assert_eq!(sim.event_revision(), 1);
    assert_eq!(sim.message(), "Gate changed.");
    assert!(!sim.snapshot()?.node(gate).unwrap().visible);
    for _ in 0..30 {
        sim.step(walk)?
    }
    assert!(sim.snapshot()?.node(player).unwrap().transform.position[0] > 2.0);
    assert_eq!(sim.prompt(), None);
    assert_eq!(e.scene(), &saved);
    let clone = e.duplicate(group, [2., 0., 3.])?;
    let children: Vec<_> = e
        .scene()
        .nodes
        .iter()
        .filter(|n| n.parent == Some(clone))
        .collect();
    assert_eq!(
        children[0].components.interaction.as_ref().unwrap().target,
        Some(children[1].id)
    );
    Ok(())
}
#[test]
fn opponent_enters_range_once_and_returns_player_to_spawn() -> Result<()> {
    let mut e = Editor::new(Scene::new("Tag"))?;
    let player = e.add(Kind::Spawn, "Player", [0.; 3])?;
    e.add(Kind::Enemy, "Watcher", [1.5, 0., 0.])?;
    let mut sim = Simulation::new(e.scene())?;
    for _ in 0..12 {
        sim.step(Input {
            movement: [1., 0.],
            jump: false,
        })?;
    }
    assert_eq!(sim.event_revision(), 1);
    assert!(sim.snapshot()?.node(player).unwrap().transform.position[0] < 0.15);
    Ok(())
}

#[test]
fn navigation_builds_triangles_routes_around_walls_and_rejects_gaps() -> Result<()> {
    let grid = Grid {
        pattern: Pattern::Labyrinth,
        origin: [0.; 3],
        width: 7,
        depth: 7,
        seed: 178,
        step: 1.,
        height: 1.5,
    };
    let mut e = Editor::new(grid.generate()?)?;
    let nav = e.scene().navigation(1, 0.2)?;
    assert_eq!(nav.triangles().count(), 98);
    let start = 2 + 7;
    let goal = 2 + 7 * 5 + 6;
    let path = nav.route(start, goal)?;
    assert!(path.len() >= 11);
    assert!(path.iter().all(|id| nav.tiles[id].center[1].abs() < 1e-5));
    assert!(nav.route(start, 2).is_err());
    let npc = e.add(Kind::Npc, "Guard", [0.; 3])?;
    let command = Command::Patrol {
        id: npc,
        start,
        goal,
        speed: 2.,
        step_height: 0.2,
    };
    e.apply(command.clone())?;
    let track = e
        .scene()
        .node(npc)
        .unwrap()
        .components
        .timeline
        .as_ref()
        .unwrap();
    assert_eq!(track.keys.len(), path.len() * 2 - 1);
    assert_eq!(
        track.keys[path.len() - 1].transform.position,
        nav.tiles[&goal].center
    );
    let mut sim = Simulation::new(e.scene())?;
    for _ in 0..30 {
        sim.step(Input::default())?;
    }
    assert_eq!(
        sim.snapshot()?.node(npc).unwrap().transform.position,
        nav.tiles[&path[1]].center
    );
    assert!(e.undo());
    e.remove(path[1])?;
    assert!(e.apply(command).is_err());
    assert!(e.scene().node(npc).unwrap().components.timeline.is_none());
    Ok(())
}
