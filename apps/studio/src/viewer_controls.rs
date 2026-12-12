use super::*;
use gpui_kit::component::{
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
};
use std::{cell::Cell, rc::Rc};

fn tally(n: usize, k: &str) -> String {
    format!("{n} {k}{}", if n == 1 { "" } else { "s" })
}
fn compact(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!("{}…", s.chars().take(n).collect::<String>())
    } else {
        s.to_owned()
    }
}
fn menu(
    cx: &mut C,
    id: &'static str,
    label: String,
    choices: Vec<String>,
    current: usize,
    select: fn(&mut Studio, usize, &mut C),
) -> AnyElement {
    let weak = cx.weak_entity();
    Button::new(id)
        .compact()
        .label(label)
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, w, _| {
            let mut m = menu
                .min_w(px(175.))
                .scrollable(true)
                .max_h((w.viewport_size().height - px(170.)).clamp(px(150.), px(510.)));
            for (i, item) in choices.iter().enumerate() {
                let weak = weak.clone();
                m = m.item(
                    PopupMenuItem::new(compact(item, 58))
                        .checked(i == current)
                        .on_click(move |_, w, cx| {
                            let _ = weak.update(cx, |s, cx| {
                                s.focus.focus(w, cx);
                                select(s, i, cx);
                                cx.notify()
                            });
                        }),
                );
            }
            m
        })
        .into_any_element()
}
fn position(point: Point<Pixels>, b: Bounds<Pixels>) -> f32 {
    (f32::from(point.x - b.origin.x) / f32::from(b.size.width).max(1.)).clamp(0., 1.)
}
fn bar() -> Div {
    row()
        .w_full()
        .flex_shrink_0()
        .px(px(10.))
        .py(px(5.))
        .gap(px(4.))
        .bg(rgb(PANEL))
        .border_color(rgb(LINE))
}
fn rule() -> Div {
    div()
        .w(px(1.))
        .h(px(18.))
        .mx(px(3.))
        .bg(rgb(LINE))
        .flex_shrink_0()
}
fn instrument(
    cx: &mut C,
    id: &'static str,
    icon: &'static str,
    text: impl Into<String>,
    active: bool,
    change: impl Fn(&mut Viewer) + 'static,
) -> Stateful<Div> {
    button(cx, id, icon, text, active, move |s, w, cx| {
        s.focus.focus(w, cx);
        change(&mut s.desk.viewer);
        s.render_view(cx);
    })
    .px(px(6.))
}
impl Studio {
    fn scrub_to(&mut self, amount: f32, cx: &mut C) {
        let v = &mut self.desk.viewer;
        let pos = amount * v.duration();
        // During a drag keep the track stable, and decode only the final video segment.
        if v.is_video() && segment(pos) != v.start {
            v.position = pos;
            cx.notify();
        } else {
            self.preview_seek(pos, cx)
        }
    }
    fn scrub_end(&mut self, cx: &mut C) {
        let v = &mut self.desk.viewer;
        if !v.scrubbing {
            return;
        }
        v.scrubbing = false;
        v.playing = v.resume;
        let pos = v.position;
        self.preview_seek(pos, cx);
        self.preview_clock(cx);
    }
    fn playhead(&self, cx: &mut C) -> AnyElement {
        let v = &self.desk.viewer;
        let duration = v.duration();
        let fraction = (v.position / duration.max(EPS)).clamp(0., 1.);
        let cell = Rc::new(Cell::new(Bounds::default()));
        let read = cell.clone();
        let drag = cell.clone();
        let bar = div()
            .id("time-track")
            .flex_1()
            .min_w(px(40.))
            .h(px(26.))
            .relative()
            .cursor_pointer()
            .flex()
            .items_center()
            .child(
                canvas(move |b, _, _| cell.set(b), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(
                div()
                    .w_full()
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(rgb(0x41464d))
                    .child(
                        div()
                            .w(relative(fraction))
                            .h_full()
                            .relative()
                            .rounded(px(2.))
                            .bg(rgb(GOLD))
                            .child(
                                div()
                                    .absolute()
                                    .top(px(-3.))
                                    .right(px(-5.))
                                    .size(px(10.))
                                    .rounded(px(5.))
                                    .bg(rgb(WHITE)),
                            ),
                    ),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    s.focus.focus(w, cx);
                    let v = &mut s.desk.viewer;
                    v.scrubbing = true;
                    v.resume = v.playing;
                    v.playing = false;
                    s.desk.stop_audio();
                    s.scrub_to(position(e.position, read.get()), cx);
                    cx.stop_propagation()
                }),
            )
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                if s.desk.viewer.scrubbing && e.pressed_button == Some(MouseButton::Left) {
                    s.scrub_to(position(e.position, drag.get()), cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| s.scrub_end(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| s.scrub_end(cx)),
            );
        row()
            .flex_1()
            .gap(px(12.))
            .child(small(stamp(v.position)).text_color(rgb(WHITE)))
            .child(bar)
            .child(small(stamp(duration)))
            .into_any_element()
    }
    fn transport(&self, width: f32, cx: &mut C) -> Div {
        let v = &self.desk.viewer;
        let mut controls = bar().border_t_1();
        if let Some(m) = v.model()
            && !m.clips().is_empty()
        {
            let active = v.view.clip.map_or(0, |i| i + 1);
            let mut clips = vec!["Rest pose".to_owned()];
            clips.extend(m.clips().iter().enumerate().map(|(i, c)| {
                format!(
                    "{}   ·   {}",
                    known(&c.name, &format!("Clip {}", i + 1)),
                    stamp(c.duration)
                )
            }));
            let text = compact(
                &clips[active],
                if width < 475. {
                    7
                } else if width < 640. {
                    12
                } else {
                    24
                },
            );
            controls = controls.child(menu(cx, "view-motion", text, clips, active, |s, i, cx| {
                let v = &mut s.desk.viewer;
                v.view.clip = i.checked_sub(1);
                if i == 0 {
                    v.playing = false
                }
                s.preview_seek(0., cx)
            }));
        }
        let mut controls = controls.child(button(
            cx,
            "view-play",
            if v.playing { "pause" } else { "play" },
            "",
            true,
            |s, w, cx| {
                s.focus.focus(w, cx);
                s.preview_play(cx)
            },
        ));
        let duration = v.duration();
        if duration > 0. {
            controls = controls
                .child(button(
                    cx,
                    "view-rewind",
                    "skip-back",
                    "",
                    false,
                    |s, _, cx| s.preview_seek(0., cx),
                ))
                .child(self.playhead(cx))
                .child(button(
                    cx,
                    "view-repeat",
                    "repeat",
                    "",
                    v.repeat,
                    |s, _, _| s.desk.viewer.repeat ^= true,
                ));
            if v.has_audio() {
                controls = controls.child(button(
                    cx,
                    "view-mute",
                    if v.muted { "volume-x" } else { "volume-2" },
                    "",
                    v.muted,
                    |s, _, cx| {
                        s.desk.viewer.muted ^= true;
                        s.preview_audio(cx)
                    },
                ))
            }
        } else {
            controls = controls.child(small("Select a clip or press Space to play").flex_1())
        }
        controls
    }
    fn mesh_options(&self, m: &Model, width: f32, cx: &mut C) -> Div {
        let v = &self.desk.viewer;
        let camera = &v.view;
        let short = width < 785.;
        let mut controls = bar()
            .border_t_1()
            .flex_wrap()
            .child(button(
                cx,
                "view-spin",
                "rotate-3d",
                if width < 525. {
                    ""
                } else if short {
                    "Spin"
                } else {
                    "Turntable"
                },
                v.spin,
                |s, w, cx| {
                    s.focus.focus(w, cx);
                    s.toggle_spin(cx)
                },
            ))
            .child(instrument(
                cx,
                "view-wire",
                "grid-3x3",
                if width < 525. { "" } else { "Wire" },
                camera.wire,
                |v| v.view.wire ^= true,
            ));
        if m.joint_count() > 0 {
            controls = controls.child(instrument(
                cx,
                "view-rig",
                "bone",
                if width < 525. {
                    ""
                } else if short {
                    "Rig"
                } else {
                    "Skeleton"
                },
                camera.skeleton,
                |v| v.view.skeleton ^= true,
            ))
        }
        if !m.materials().is_empty() {
            let active = camera.material.map_or(0, |i| i + 1);
            let mut labels = vec![tally(m.materials().len(), "material")];
            labels.extend(
                m.materials()
                    .iter()
                    .enumerate()
                    .map(|(i, a)| format!("{}   {}", i + 1, known(&a.name, "Material"))),
            );
            controls = controls.child(menu(
                cx,
                "view-material",
                compact(&labels[active], if width < 510. { 7 } else { 16 }),
                labels,
                active,
                |s, i, cx| {
                    s.desk.viewer.view.material = i.checked_sub(1);
                    s.render_view(cx)
                },
            ));
        }
        if m.lod_count() > 1 {
            controls = controls.child(menu(
                cx,
                "view-detail",
                format!("LOD {}", camera.lod),
                (0..m.lod_count()).map(|i| format!("LOD {i}")).collect(),
                camera.lod,
                |s, i, cx| {
                    s.desk.viewer.view.lod = i;
                    s.render_view(cx)
                },
            ))
        }
        if m.morph_count() > 0 {
            controls = controls
                .child(menu(
                    cx,
                    "view-shape",
                    format!("Shape {}", camera.target + 1),
                    (1..=m.morph_count())
                        .map(|i| format!("Shape {i}"))
                        .collect(),
                    camera.target,
                    |s, i, cx| {
                        s.desk.viewer.view.target = i;
                        s.render_view(cx)
                    },
                ))
                .child(menu(
                    cx,
                    "view-weight",
                    format!("{:.0}%", camera.morph * 100.),
                    (0..=10).map(|i| format!("{}%", i * 10)).collect(),
                    (camera.morph * 10.).round() as usize,
                    |s, i, cx| {
                        s.desk.viewer.view.morph = i as f32 / 10.;
                        s.render_view(cx)
                    },
                ))
        }
        controls
            .child(rule())
            .child(instrument(
                cx,
                "view-light",
                "sun",
                if width < 490. {
                    String::new()
                } else {
                    format!("{}°", camera.light.to_degrees().round() as i32)
                },
                camera.light != 0.,
                |v| {
                    v.view.light = (v.view.light + std::f32::consts::FRAC_PI_4)
                        .rem_euclid(std::f32::consts::TAU)
                },
            ))
            .child(self.exposure(cx))
            .when_some(v.saved_light.as_ref(), |d, (_, name)| {
                d.child(instrument(
                    cx,
                    "view-ibl",
                    "globe",
                    compact(name, 15),
                    camera.lighting.is_some(),
                    |v| {
                        v.view.lighting = if v.view.lighting.is_some() {
                            None
                        } else {
                            v.saved_light.as_ref().map(|p| p.0)
                        }
                    },
                ))
            })
    }
    fn exposure(&self, cx: &mut C) -> AnyElement {
        let ev = self.desk.viewer.view.exposure;
        menu(
            cx,
            "view-exposure",
            format!("{ev:+.1} EV"),
            (-16..=16)
                .map(|i| format!("{:+.1} EV", i as f32 * 0.5))
                .collect(),
            (ev * 2. + 16.) as usize,
            |s, i, cx| {
                let ev = i as f32 * 0.5 - 8.;
                s.desk.viewer.view.exposure = ev;
                s.desk.viewer.media.exposure = ev;
                s.render_view(cx)
            },
        )
    }

    fn media_options(&self, cx: &mut C) -> Div {
        let v = &self.desk.viewer;
        let mut d = bar().flex_wrap().border_t_1();
        if v.panorama() {
            let saved = v
                .saved_light
                .as_ref()
                .is_some_and(|(_, name)| v.target.as_ref().is_some_and(|a| a.name == *name));
            d = d
                .child(instrument(
                    cx,
                    "view-env",
                    "globe",
                    "Perspective",
                    v.media.sphere,
                    |v| v.media.sphere ^= true,
                ))
                .child(button(
                    cx,
                    "env-spin",
                    "rotate-3d",
                    "Spin",
                    v.spin,
                    |s, _, cx| s.toggle_spin(cx),
                ))
                .child(self.exposure(cx))
                .child(button(
                    cx,
                    "view-lighting",
                    "sun",
                    if saved {
                        "Clear model lighting"
                    } else {
                        "Use for model lighting"
                    },
                    saved,
                    move |s, _, cx| {
                        let v = &mut s.desk.viewer;
                        if saved {
                            v.saved_light = None;
                            s.status = "Using studio lighting".into();
                            return;
                        }
                        if let Some(Source::Media(m)) = v.data.clone() {
                            let name = v
                                .target
                                .as_ref()
                                .map(|a| a.name.clone())
                                .unwrap_or_default();
                            let ticket = v.ticket;
                            cx.spawn(async move |this, cx| {
                                let light = cx
                                    .background_executor()
                                    .spawn(async move { m.lighting() })
                                    .await;
                                let _ = this.update(cx, |s, cx| {
                                    if let Some(light) = light
                                        && s.desk.viewer.ticket == ticket
                                    {
                                        s.desk.viewer.saved_light = Some((light, name));
                                        s.status = "Environment ready for the next model".into();
                                        cx.notify()
                                    }
                                });
                            })
                            .detach();
                        }
                    },
                ))
        }
        if v.sprites() {
            let media = &v.media;
            let grid = |caption: &str| (1..=64).map(|i| format!("{i} {caption}")).collect();
            d = d
                .child(glyph("grid-2x2"))
                .child(small("Sprite sheet"))
                .child(menu(
                    cx,
                    "sprite-x",
                    format!("{} columns", media.columns),
                    grid("columns"),
                    media.columns as usize - 1,
                    |s, i, cx| {
                        s.desk.viewer.media.columns = i as u32 + 1;
                        s.preview_seek(0., cx)
                    },
                ))
                .child(menu(
                    cx,
                    "sprite-y",
                    format!("{} rows", media.rows),
                    grid("rows"),
                    media.rows as usize - 1,
                    |s, i, cx| {
                        s.desk.viewer.media.rows = i as u32 + 1;
                        s.preview_seek(0., cx)
                    },
                ))
                .child(menu(
                    cx,
                    "sprite-rate",
                    format!("{} fps", media.fps),
                    (1..=60).map(|i| format!("{i} fps")).collect(),
                    media.fps as usize - 1,
                    |s, i, cx| {
                        s.desk.viewer.media.fps = i as f32 + 1.;
                        s.preview_seek(0., cx)
                    },
                ))
                .when(media.columns * media.rows > 1, |d| {
                    d.child(button(
                        cx,
                        "clear-sprite",
                        "x",
                        "Reset",
                        false,
                        |s, _, cx| {
                            s.preview_pause();
                            s.desk.viewer.media = MediaView::default();
                            s.preview_seek(0., cx)
                        },
                    ))
                });
        }
        d
    }
    fn doc_options(&self, cx: &mut C) -> Div {
        let mut controls = bar().border_t_1().child(small("TextureCraft"));
        for (label, mode) in [
            ("Mesh", Mode::Native),
            ("Painted", Mode::Document),
            ("UV", Mode::Uv),
        ] {
            controls = controls.child(button(
                cx,
                format!("texturecraft-{label}"),
                "",
                label,
                self.desk.viewer.mode == mode,
                move |s, _, cx| {
                    s.preview_pause();
                    let v = &mut s.desk.viewer;
                    let yaw = v.view.yaw;
                    let pitch = v.view.pitch;
                    let Some(a) = v.target.clone() else { return };
                    v.clear(cx);
                    v.begin(a);
                    v.mode = mode;
                    v.view.yaw = yaw;
                    v.view.pitch = pitch;
                    s.render_view(cx)
                },
            ));
        }
        controls
    }
    fn viewport(&mut self, item: &Item, cx: &mut C) -> AnyElement {
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let stage = bounds.clone();
        let canvas = canvas(move |b, _, _| stage.set(b), |_, _, _, _| {})
            .absolute()
            .inset_0();
        let mut d = col()
            .items_center()
            .justify_center()
            .id("preview-surface")
            .relative()
            .min_h_0()
            .min_w_0()
            .flex_1()
            .overflow_hidden()
            .bg(rgb(0x0e1013))
            .child(canvas)
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                let v = &mut s.desk.viewer;
                let Some((last, button)) = v.drag.take() else {
                    return;
                };
                if e.pressed_button != Some(button) {
                    return;
                }
                let b = bounds.get();
                let side = f32::from(b.size.width.min(b.size.height)).max(40.);
                v.move_camera(
                    f32::from(e.position.x - last.x) / side,
                    f32::from(e.position.y - last.y) / side,
                    button != MouseButton::Left || e.modifiers.shift,
                );
                v.drag = Some((e.position, button));
                s.render_view(cx)
            }))
            .on_scroll(cx.listener(|s, e: &ScrollEvent, _, cx| {
                let v = &mut s.desk.viewer;
                if v.data.is_none() || v.is_audio() {
                    return;
                }
                let y = f32::from(e.delta.pixel_delta(px(32.)).y);
                v.zoom((y * 0.004).clamp(-0.8, 0.8).exp());
                s.render_view(cx);
                cx.stop_propagation()
            }));
        for mouse in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
            d = d
                .on_mouse_down(
                    mouse,
                    cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                        s.focus.focus(w, cx);
                        let v = &mut s.desk.viewer;
                        if v.data.is_some() && !v.is_audio() {
                            v.drag = Some((e.position, mouse))
                        }
                    }),
                )
                .on_mouse_up(mouse, cx.listener(|s, _, _, _| s.desk.viewer.drag = None))
                .on_mouse_up_out(mouse, cx.listener(|s, _, _, _| s.desk.viewer.drag = None));
        }
        if let Some(frame) = &self.desk.viewer.frame {
            d = d.child(
                img(frame.clone())
                    .absolute()
                    .inset_0()
                    .min_w_0()
                    .min_h_0()
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
        } else {
            d = d.child(self.picture(item))
        }
        let v = &self.desk.viewer;
        if (v.frame.is_none() && v.inflight) || v.buffering || v.audio_pending {
            d = d.child(
                row()
                    .absolute()
                    .left(px(12.))
                    .top(px(12.))
                    .px(px(10.))
                    .h(px(30.))
                    .rounded(px(4.))
                    .bg(rgb(PANEL))
                    .child(glyph("loader").text_color(rgb(GOLD)))
                    .child(small(if v.audio_pending {
                        "Starting audio…"
                    } else if v.buffering {
                        "Buffering…"
                    } else {
                        "Building preview…"
                    })),
            )
        }
        d.into_any_element()
    }
    pub fn viewer_panel(&mut self, item: &Item, width: f32, cx: &mut C) -> AnyElement {
        let viewport = self.viewport(item, cx);
        let v = &self.desk.viewer;
        let short = width < 720.;
        let mut header = bar()
            .border_b_1()
            .child(button(
                cx,
                "view-back",
                "chevron-left",
                "",
                false,
                |s, w, cx| {
                    s.focus.focus(w, cx);
                    s.preview_step(-1, cx)
                },
            ))
            .child(button(
                cx,
                "view-forward",
                "chevron-right",
                "",
                false,
                |s, w, cx| {
                    s.focus.focus(w, cx);
                    s.preview_step(1, cx)
                },
            ))
            .child(rule())
            .child(self.source_icon(item.site_id(), 18.))
            .child(
                col()
                    .flex_1()
                    .child(line(item.name().to_owned()).font_weight(FontWeight::SEMIBOLD))
                    .child(small(format!(
                        "{}    /    {}",
                        item.site(),
                        known(item.creator(), "Unknown creator")
                    ))),
            );
        if v.data.is_some() && !v.is_audio() {
            header = header
                .child(instrument(
                    cx,
                    "view-zoom-out",
                    "zoom-out",
                    "",
                    false,
                    |v| v.zoom(0.8),
                ))
                .child(instrument(
                    cx,
                    "view-home",
                    "focus",
                    if short {
                        String::new()
                    } else if v.model().is_some() {
                        format!("{:.0}%", 100. * v.view.zoom / View::default().zoom)
                    } else {
                        format!("{:.0}%", v.media.zoom * 100.)
                    },
                    false,
                    Viewer::home,
                ))
                .child(instrument(cx, "view-zoom-in", "zoom-in", "", false, |v| {
                    v.zoom(1.25)
                }))
                .child(rule());
        }
        header = header
            .child(button(
                cx,
                "view-expand",
                if v.expanded {
                    "minimize-2"
                } else {
                    "maximize-2"
                },
                "",
                v.expanded,
                |s, w, cx| {
                    s.focus.focus(w, cx);
                    s.expand_preview()
                },
            ))
            .child(button(
                cx,
                "view-close",
                "x",
                if short { "" } else { "Close" },
                false,
                |s, w, cx| {
                    s.focus.focus(w, cx);
                    s.leave_preview(cx)
                },
            ));
        let mut out = col()
            .flex_1()
            .overflow_hidden()
            .child(header)
            .child(viewport);
        if let Some(e) = &v.error {
            out = out.child(
                bar()
                    .border_t_1()
                    .child(glyph("triangle-alert").text_color(rgb(GOLD)))
                    .child(line(e.clone()).flex_1())
                    .child(button(
                        cx,
                        "view-retry",
                        "rotate-ccw",
                        "Retry",
                        false,
                        |s, _, cx| s.preview(true, cx),
                    )),
            );
        }
        if v.format() == "tcraft" {
            out = out.child(self.doc_options(cx))
        }
        if let Some(m) = v.model() {
            out = out.child(self.mesh_options(m, width, cx));
            if let Some(i) = v.view.material
                && let Some(a) = m.materials().get(i)
            {
                let channels = [
                    ("Color", a.texture),
                    ("Metal / roughness", a.metallic_roughness_texture),
                    ("Normal", a.normal_texture),
                    ("AO", a.occlusion_texture),
                    ("Emission", a.emissive_texture),
                ];
                let maps = channels
                    .iter()
                    .filter_map(|(name, index)| index.map(|_| *name))
                    .collect::<Vec<_>>()
                    .join("  ·  ");
                let [r, g, b, _] = a
                    .base_color
                    .map(|x| (x.clamp(0., 1.).powf(1. / 2.2) * 255.) as u32);
                out = out.child(
                    bar()
                        .child(
                            div()
                                .size(px(14.))
                                .rounded(px(3.))
                                .bg(rgb((r << 16) | (g << 8) | b)),
                        )
                        .child(small(format!(
                            "{}     Metal {:.2}    Roughness {:.2}     {}",
                            known(&a.name, "Material"),
                            a.metallic,
                            a.roughness,
                            maps
                        ))),
                );
            }
        } else if v.panorama() || v.sprites() {
            out = out.child(self.media_options(cx))
        }
        if v.duration() > 0. || v.model().is_some_and(|m| !m.clips().is_empty()) {
            out = out.child(self.transport(width, cx))
        }
        let info = if let Some(m) = v.model() {
            [
                tally(m.triangles, "triangle"),
                tally(m.texture_count(), "texture"),
                tally(m.joint_count(), "joint"),
                tally(m.clips().len(), "clip"),
            ]
            .join("   ·   ")
        } else if v.is_audio() {
            "Waveform    /    Space to play".to_string()
        } else if v.is_video() {
            "15 fps video preview    /    Space to play".to_string()
        } else if let Some(m) = v.media_data() {
            if m.frames() > 1 {
                format!("{} frames", m.frames())
            } else {
                v.format().to_ascii_uppercase()
            }
        } else if v.target.is_none() {
            if matches!(item, Item::Web(_)) {
                "Listing preview".into()
            } else {
                "File preview".into()
            }
        } else {
            v.format().to_ascii_uppercase()
        };
        let hint = if v.can_orbit() {
            "Drag to orbit    ·    Shift to pan    ·    Scroll to zoom"
        } else if v.is_audio() || v.data.is_none() {
            "← →  Browse    ·    Esc  Close"
        } else {
            "Drag to pan    ·    Scroll to zoom    ·    R  Reset"
        };
        out.when(width >= 480., |d| {
            d.child(
                bar()
                    .border_t_1()
                    .child(small(info))
                    .child(spacer())
                    .when(width > 645., |d| d.child(small(hint))),
            )
        })
        .into_any_element()
    }
}
