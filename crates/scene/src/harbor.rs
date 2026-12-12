use super::*;

impl Scene {
    /// A small, original collection challenge using the same components available in the editor.
    /// Head east down the quay. The third bell is on a low plinth and requires a jump.
    pub fn harbor(name: impl Into<String>) -> Result<Self> {
        let mut scene = Self::new(name);
        scene.theme = Theme::Harbor;
        let mut e = Editor::new(scene)?;
        e.add(Kind::Spawn, "Arrival", [-5., 0., 0.])?;
        let dock = e.add(Kind::Group, "Quay", [0.; 3])?;
        for (name, position, scale, color) in [
            ("Pier", [0., -0.15, 0.], [14., 0.3, 5.], [115, 83, 68, 255]),
            (
                "Seaward rail",
                [0., 0.35, -2.3],
                [14., 0.7, 0.2],
                [58, 83, 101, 255],
            ),
            (
                "Landward rail",
                [0., 0.35, 2.3],
                [14., 0.7, 0.2],
                [58, 83, 101, 255],
            ),
            (
                "Far mooring",
                [6.9, 0.6, 0.],
                [0.2, 1.2, 4.6],
                [56, 81, 104, 255],
            ),
            (
                "Near mooring",
                [-6.9, 0.6, 0.],
                [0.2, 1.2, 4.6],
                [56, 81, 104, 255],
            ),
            (
                "Bell plinth",
                [4., 0.3, 0.],
                [2., 0.6, 2.],
                [32, 127, 144, 255],
            ),
        ] {
            let id = e.add(Kind::Box, name, position)?;
            e.apply_many([
                Command::Body {
                    id,
                    body: Body::Fixed,
                },
                Command::Color { id, color },
                Command::Transform {
                    id,
                    transform: Transform {
                        position,
                        scale,
                        ..Default::default()
                    },
                },
                Command::Reparent {
                    id,
                    parent: Some(dock),
                    keep_world: false,
                },
            ])?;
        }
        for (name, position) in [
            ("First bell", [-3., 0.8, 0.]),
            ("Second bell", [0., 0.8, 0.]),
            ("Signal bell", [4., 1.45, 0.]),
        ] {
            let id = e.add(Kind::Objective, name, position)?;
            e.transform(
                id,
                Transform {
                    position,
                    scale: [0.55, 0.75, 0.55],
                    ..Default::default()
                },
            )?;
        }
        e.add(Kind::Light, "Sunset", [2., 5., -3.])?;
        e.add(Kind::Camera, "Promenade", [0., 7., 9.])?;
        Ok(e.scene().clone())
    }
}
