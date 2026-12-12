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
