use super::*;
use mw_scene::{Editor, Kind, Scene};
impl Studio {
    pub(super) fn workstation(&self, cx: &mut C) -> AnyElement {
        let mut p = col()
            .flex_1()
            .p(px(18.))
            .gap(px(6.))
            .id("tool-stack")
            .overflow_y_scroll()
            .child(
                row()
                    .child(
                        line("Creative tools")
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.)),
                    )
                    .child(spacer())
                    .child(button(
                        cx,
                        "scan",
                        "folder-search",
                        "Connect workstation",
                        false,
                        |s, _, _| {
                            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                                let tx = s.tx.clone();
                                s.status = "Checking executable identities…".into();
                                std::thread::spawn(move || {
                                    let r = mw_sdk::tools::Workstation::scan(&d).and_then(|ws| {
                                        ws.save()?;
                                        Ok(ws)
                                    });
                                    post(&tx, move |s, _| match r {
                                        Ok(ws) => {
                                            s.desk.tools = ws;
                                            s.status = "Workstation connected".into()
                                        }
                                        Err(e) => s.status = e,
                                    })
                                });
                            }
                        },
                    )),
            )
            .child(small(
                "Open an editor, run its CLI here or copy a command for your terminal.",
            ));
        let mut items = self.desk.tools.tools.values().collect::<Vec<_>>();
        items.sort_by_key(|t| (&t.family, &t.id));
        let mut family = String::new();
        for tool in items {
            if family != tool.family {
                family = tool.family.clone();
                p = p.child(label(family.to_uppercase()))
            }
            let id = tool.id.clone();
            let key = id.clone();
            let mut r = row()
                .bg(rgb(PANEL))
                .px(px(12.))
                .h(px(47.))
                .flex_shrink_0()
                .child(glyph("app-window").text_color(rgb(GOLD)))
                .child(line(id.clone()).w(px(147.)))
                .child(small(tool.cli.display().to_string()).flex_1());
            if tool.probe.is_some() {
                let t = tool.clone();
                r = r.child(button(
                    cx,
                    format!("probe-{id}"),
                    "activity",
                    "Check",
                    false,
                    move |s, _, _| {
                        let t = t.clone();
                        s.work("Checking CLI…", move |_| t.probe())
                    },
                ))
            }
            if tool.gui.is_some() {
                let name = id.clone();
                r = r.child(button(
                    cx,
                    format!("launch-{id}"),
                    "external-link",
                    "Open",
                    false,
                    move |s, _, _| s.launch(name.clone(), None),
                ))
            }
            let name = id.clone();
            r = r.child(button(
                cx,
                format!("terminal-{id}"),
                "terminal",
                "Run",
                self.console.tool == id,
                move |s, w, cx| s.choose_command(name.clone(), w, cx),
            ));
            let probe = tool.probe.as_deref().unwrap_or_default().to_owned();
            r = r.child(button(
                cx,
                format!("copy-{id}"),
                "copy",
                "CLI",
                false,
                move |s, _, cx| {
                    let cmd = format!("mw app run {key} -- {probe}");
                    cx.write_to_clipboard(ClipboardItem::new_string(cmd.clone()));
                    s.status = format!("Copied {cmd}")
                },
            ));
            p = p.child(r);
        }
        let mut pane = col().flex_1().child(p);
        if !self.console.tool.is_empty() {
            pane = pane.child(self.console_view(cx))
        }
        pane.into_any_element()
    }
    fn console_view(&self, cx: &mut C) -> AnyElement {
        let c = &self.console;
        let mut head = row()
            .child(glyph("terminal").text_color(rgb(GOLD)))
            .child(line(c.tool.clone()).font_weight(FontWeight::SEMIBOLD))
            .child(small(c.status.clone()).flex_1())
            .child(button(
                cx,
                "cmd-fold",
                if c.folded {
                    "chevron-up"
                } else {
                    "chevron-down"
                },
                "",
                false,
                |s, _, _| s.console.folded = !s.console.folded,
            ));
        if let Some(stop) = &c.stop {
            let handle = stop.clone();
            head = head.child(button(
                cx,
                "cmd-stop",
                "square",
                "Stop",
                false,
                move |s, _, _| {
                    handle.request();
                    s.console.status = "Stopping…".into()
                },
            ))
        } else {
            head = head.child(button(cx, "cmd-close", "x", "", false, |s, w, cx| {
                s.console.args.update(cx, |i, cx| i.set_value("", w, cx));
                s.console.output.clear();
                s.console.tool.clear();
            }));
        }
        let mut pane = col()
            .flex_shrink_0()
            .px(px(14.))
            .py(px(7.))
            .gap(px(6.))
            .bg(rgb(PANEL))
            .border_t_1()
            .border_color(rgb(LINE))
            .child(head);
        if c.folded {
            return pane.into_any_element();
        }
        let mut controls = row().child(
            div().flex_1().min_w_0().child(
                Input::new(&c.args)
                    .cleanable(true)
                    .aria_label("Tool arguments"),
            ),
        );
        if c.stop.is_none() {
            controls = controls.child(primary(button(
                cx,
                "cmd-start",
                "play",
                "Run",
                false,
                |s, _, cx| s.run_command(cx),
            )));
        }
        let mut path = row()
            .child(button(
                cx,
                "cmd-cwd",
                "folder-open",
                "Working folder",
                false,
                |s, _, _| {
                    if s.console.stop.is_none()
                        && let Some(folder) = rfd::FileDialog::new().pick_folder()
                    {
                        s.console.folder = folder
                    }
                },
            ))
            .child(small(c.folder.display().to_string()).flex_1());
        if !c.output.is_empty() {
            path = path.child(button(
                cx,
                "cmd-copy",
                "copy",
                "Copy output",
                false,
                |s, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(s.console.output.clone()))
                },
            ));
        }
        pane = pane.child(controls).child(path);
        if c.output.is_empty() {
            pane=pane.child(small("Runs directly without a shell. Use a separate terminal for interactive input. Keep secrets out of arguments."))
        } else {
            let tail = c
                .output
                .lines()
                .rev()
                .take(80)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            pane = pane.child(
                div()
                    .id("cmd-output")
                    .px(px(9.))
                    .py(px(6.))
                    .h(px(132.))
                    .bg(rgb(BLACK))
                    .font_family("Cascadia Mono")
                    .text_size(px(12.))
                    .text_color(rgb(TEXT))
                    .overflow_y_scroll()
                    .child(tail),
            );
        }
        pane.into_any_element()
    }
    pub(super) fn map_panel(&mut self, cx: &mut C, width: f32) -> AnyElement {
        let scene = self
            .desk
            .play
            .as_ref()
            .and_then(|p| p.snapshot().ok())
            .unwrap_or_else(|| self.desk.editor.scene().clone());
        let mut side = panel()
            .w(px(216.))
            .p(px(10.))
            .border_r_1()
            .id("hierarchy")
            .overflow_y_scroll();
        side = side
            .child(label("SCENE"))
            .child(line(scene.name.clone()).text_size(px(15.)).mb(px(9.)));
        for n in &scene.nodes {
            let id = n.id;
            let icon = match n.kind {
                Kind::Asset => "box",
                Kind::Spawn => "person-standing",
                Kind::Light => "sun",
                Kind::Terrain => "mountain",
                Kind::Objective => "flag",
                _ => "component",
            };
            side = side.child(button(
                cx,
                format!("node-{id}"),
                icon,
                n.name.clone(),
                self.desk.selected == id,
                move |s, w, cx| {
                    s.desk.selected = id;
                    s.focus.focus(w, cx)
                },
            ))
        }
        side = side.child(label("ADD FROM LIBRARY"));
        for item in &self.local {
            if let Item::Local(a) = item {
                if a.source.mature {
                    continue;
                }
                let a = a.clone();
                side = side.child(button(
                    cx,
                    format!("map-{}", a.id),
                    "plus",
                    a.name.clone(),
                    false,
                    move |s, w, cx| {
                        s.place(&a);
                        s.focus.focus(w, cx)
                    },
                ))
            }
        }
        let mut bar = row()
            .h(px(43.))
            .flex_shrink_0()
            .bg(rgb(PANEL))
            .px(px(8.))
            .gap(px(3.));
        bar = bar
            .child(button(
                cx,
                "load-map",
                "folder-open",
                "Open",
                false,
                |s, _, _| {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Workshop scene", &["json"])
                        .pick_file()
                    {
                        let r = std::fs::read_to_string(&path)
                            .map_err(msg)
                            .and_then(|v| Scene::from_json(&v))
                            .and_then(Editor::new);
                        match r {
                            Ok(e) => {
                                s.desk.stop_play();
                                s.desk.editor = e;
                                s.desk.selected = 0;
                                s.desk.error = None;
                                s.status = "Loaded a working copy".into();
                                if s.desk.file.exists() {
                                    s.desk.file = s.root().join(".modworkshop").join(format!(
                                        "scene-{}.json",
                                        std::time::SystemTime::now()
                                            .duration_since(std::time::UNIX_EPOCH)
                                            .unwrap_or_default()
                                            .as_millis()
                                    ))
                                }
                                if let Err(e) = s.desk.store() {
                                    s.status = e
                                }
                            }
                            Err(e) => s.status = e,
                        }
                    }
                },
            ))
            .child(button(
                cx,
                "save-map",
                "save",
                "Save as",
                false,
                |s, _, _| {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_file_name("world.scene.json")
                        .save_file()
                    {
                        if p.exists() {
                            s.status =
                                "Choose a new scene name to preserve the existing file".into();
                            return;
                        }
                        s.status = match mw_sdk::save_json(&p, s.desk.editor.scene()) {
                            Ok(()) => format!("Saved {}", p.display()),
                            Err(e) => e.to_string(),
                        };
                    }
                },
            ))
            .child(button(cx, "undo", "undo-2", "", false, |s, _, _| {
                s.map_edit(|e, _| {
                    e.undo();
                    Ok(0)
                })
            }))
            .child(button(cx, "redo", "redo-2", "", false, |s, _, _| {
                s.map_edit(|e, _| {
                    e.redo();
                    Ok(0)
                })
            }));
        for (k, name, icon) in [
            (Kind::Box, "Box", "box"),
            (Kind::Terrain, "Floor", "mountain"),
            (Kind::Spawn, "Spawn", "person-standing"),
            (Kind::Objective, "Goal", "flag"),
        ] {
            bar = bar.child(button(
                cx,
                name,
                icon,
                if width > 1030. { name } else { "" },
                false,
                move |s, w, cx| {
                    s.map_add(k);
                    s.focus.focus(w, cx)
                },
            ))
        }
        bar = bar.child(spacer()).child(primary(button(
            cx,
            "play",
            "play",
            if self.desk.play.is_some() {
                "Stop"
            } else {
                "Play"
            },
            false,
            |s, w, cx| {
                s.focus.focus(w, cx);
                s.toggle_play(cx)
            },
        )));
        let mut canvas = div()
            .flex_1()
            .relative()
            .overflow_hidden()
            .bg(rgb(0x101316))
            .id("map-canvas")
            .on_click(cx.listener(|s, _, w, cx| s.focus.focus(w, cx)));
        let scale = self.desk.scale;
        for i in -40..=40 {
            let c = rgb(if i == 0 {
                0x495562
            } else if i % 5 == 0 {
                0x2d333a
            } else {
                0x1c2227
            });
            canvas = canvas
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left(relative(0.5))
                        .ml(px(i as f32 * scale))
                        .w(px(1.))
                        .h_full()
                        .bg(c),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top(relative(0.5))
                        .mt(px(i as f32 * scale))
                        .h(px(1.))
                        .w_full()
                        .bg(c),
                );
        }
        let mut objects = scene.overhead().unwrap_or_default();
        objects.sort_by_key(|(id, _)| scene.node(*id).is_none_or(|n| n.kind != Kind::Terrain));
        for (id, [x, z]) in objects {
            let Some(n) = scene.node(id) else { continue };
            let selected = id == self.desk.selected;
            let sx = (n.transform.scale[0] * scale).clamp(15., 1600.);
            let sz = (n.transform.scale[2] * scale).clamp(15., 1600.);
            let rgbc = (n.color[0] as u32) << 16 | (n.color[1] as u32) << 8 | n.color[2] as u32;
            let mut d = col()
                .absolute()
                .left(relative(0.5))
                .top(relative(0.5))
                .ml(px(x * scale - sx / 2.))
                .mt(px(z * scale - sz / 2.))
                .w(px(sx))
                .h(px(sz))
                .bg(rgba(
                    rgbc << 8 | if n.kind == Kind::Terrain { 32 } else { 130 },
                ))
                .border_1()
                .border_color(rgb(if selected { GOLD } else { rgbc }))
                .items_center()
                .justify_center()
                .id(("map-object", id as usize))
                .cursor_pointer()
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.desk.selected = id;
                    s.focus.focus(w, cx);
                    cx.notify()
                }));
            if let Some(item) = self
                .local
                .iter()
                .find(|i| Some(&i.key()) == n.asset_id.as_ref())
                .cloned()
            {
                d = d.child(self.picture(&item))
            } else if n.kind != Kind::Terrain {
                d = d.child(glyph(match n.kind {
                    Kind::Spawn => "person-standing",
                    Kind::Objective => "flag",
                    _ => "box",
                }))
            }
            canvas = canvas.child(d)
        }
        let mut props = panel()
            .w(px(234.))
            .px(px(12.))
            .gap(px(6.))
            .border_l_1()
            .child(label("TRANSFORM"));
        if let Some(n) = scene.node(self.desk.selected) {
            props = props
                .child(line(n.name.clone()))
                .child(small(format!("{:?}   /   {:?}", n.kind, n.body)));
            for (group, values) in [
                ("Position", n.transform.position),
                ("Rotation", n.transform.rotation),
                ("Scale", n.transform.scale),
            ] {
                props = props.child(label(group.to_uppercase()));
                for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                    let mut l = row()
                        .child(small(name))
                        .child(line(format!("{:.2}", values[axis])))
                        .child(spacer());
                    for sign in [-1., 1.] {
                        l = l.child(button(
                            cx,
                            format!("{group}{axis}{sign}"),
                            if sign < 0. { "minus" } else { "plus" },
                            "",
                            false,
                            move |s, w, cx| {
                                s.map_edit(|e, id| {
                                    let mut t = e.scene().node(id).ok_or("No selection")?.transform;
                                    match group {
                                        "Position" => t.position[axis] += 0.25 * sign,
                                        "Scale" => {
                                            t.scale[axis] = (t.scale[axis] + 0.25 * sign).max(0.05)
                                        }
                                        _ => t.rotation[axis] += 15. * sign,
                                    }
                                    e.transform(id, t)?;
                                    Ok(id)
                                });
                                s.focus.focus(w, cx)
                            },
                        ))
                    }
                    props = props.child(l)
                }
            }
            props = props
                .child(button(
                    cx,
                    "duplicate",
                    "copy",
                    "Duplicate",
                    false,
                    |s, _, _| s.map_edit(|e, id| e.duplicate(id, [1., 0., 1.])),
                ))
                .child(button(
                    cx,
                    "remove",
                    "minus",
                    "Remove from map",
                    false,
                    |s, _, _| {
                        s.map_edit(|e, id| {
                            e.remove(id)?;
                            Ok(0)
                        })
                    },
                ))
        } else {
            props = props.child(small("Choose an object to edit"))
        }
        let center = col().flex_1().child(bar).child(canvas).child(
            row()
                .bg(rgb(PANEL))
                .px(px(8.))
                .child(small(
                    "Top   /   XZ    ·    1 m    ·    Arrows move    ·    R rotates",
                ))
                .child(spacer())
                .child(button(cx, "out", "minus", "", false, |s, _, _| {
                    s.desk.scale = (s.desk.scale / 1.25).max(12.)
                }))
                .child(button(cx, "in", "plus", "", false, |s, _, _| {
                    s.desk.scale = (s.desk.scale * 1.25).min(100.)
                })),
        );
        row()
            .size_full()
            .gap_0()
            .items_stretch()
            .child(side)
            .child(center)
            .when(width > 1010., |r| {
                r.child(props.id("map-props").overflow_y_scroll())
            })
            .into_any_element()
    }
}
