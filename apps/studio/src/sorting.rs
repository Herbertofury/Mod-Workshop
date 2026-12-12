use super::*;
use gpui_kit::component::{
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
};
use mw_sdk::ordering::{Card, Field};

impl Item {
    pub fn metric(&self) -> Card<'_> {
        match self {
            Item::Local(file) => Card::File(file),
            Item::Web(offer) => Card::Listing(offer),
        }
    }
}
impl Studio {
    pub fn order_gallery(&mut self) {
        let field = Field::at(self.l.sort);
        self.ranks.clear();
        if field == Field::Relevance {
            return;
        }
        if field == Field::Rank {
            let mut providers = HashMap::<&str, u64>::new();
            for i in &self.remote {
                let rank = providers.entry(i.site_id()).or_default();
                *rank += 1;
                self.ranks.insert(i.key(), *rank);
            }
        }
        let mut missing = 0;
        self.rows.sort_by_cached_key(|i| {
            let rank = if field == Field::Rank {
                self.links
                    .listing_key(i)
                    .and_then(|k| self.ranks.get(&k).copied())
            } else {
                None
            };
            let k = self
                .links
                .card(i, field)
                .key(field, field.desc() ^ self.l.flip, rank);
            if k.missing() {
                missing += 1
            }
            k
        });
        let note = match field {
            Field::Rank => "Source order within loaded results",
            Field::Rating => "Community rating reported by source",
            Field::Quality => "Resolution or explicit HQ / MQ / LQ edition",
            Field::Size => "Original or first available variant",
            _ => field.label(),
        };
        let known = self.rows.len() - missing;
        self.sort_note = if missing > 0 {
            format!("{note}   /   {known} reported  ·  {missing} unknown last")
        } else {
            note.to_owned()
        };
    }
    fn change_order(&mut self, field: Field, flip: bool, cx: &mut C) {
        self.l.sort = field as usize;
        self.l.flip = flip;
        self.scroll = UniformListScrollHandle::new();
        self.rebuild(cx);
        self.save();
        cx.notify()
    }
    pub(super) fn sort_picker(&self, cx: &mut C, narrow: bool) -> AnyElement {
        let weak = cx.weak_entity();
        let current = Field::at(self.l.sort);
        let descending = current.desc() ^ self.l.flip;
        let label = if narrow { "Sort" } else { current.label() };
        let picker = Button::new("sort-field")
            .compact()
            .label(label)
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, _| {
                let mut menu = menu
                    .min_w(px(202.))
                    .scrollable(true)
                    .max_h((window.viewport_size().height - px(208.)).clamp(px(235.), px(540.)));
                let groups: &[(&str, &[Field])] = &[
                    (
                        "Discover",
                        &[
                            Field::Relevance,
                            Field::Rank,
                            Field::Rating,
                            Field::Downloads,
                            Field::Likes,
                            Field::Views,
                            Field::Votes,
                            Field::Variants,
                        ],
                    ),
                    ("Dates", &[Field::Published, Field::Updated, Field::Added]),
                    (
                        "Library",
                        &[
                            Field::Name,
                            Field::Favorite,
                            Field::Mine,
                            Field::Local,
                            Field::Creator,
                            Field::Source,
                            Field::Category,
                            Field::License,
                            Field::Projects,
                        ],
                    ),
                    (
                        "Technical",
                        &[
                            Field::Quality,
                            Field::Size,
                            Field::Format,
                            Field::Resolution,
                            Field::Triangles,
                            Field::Vertices,
                            Field::Animations,
                            Field::Bones,
                            Field::Meshes,
                            Field::Materials,
                            Field::Textures,
                        ],
                    ),
                    (
                        "Media",
                        &[
                            Field::Bitrate,
                            Field::Channels,
                            Field::Bpm,
                            Field::Duration,
                            Field::SampleRate,
                        ],
                    ),
                ];
                for &(group, fields) in groups {
                    menu = menu.label(group);
                    for field in fields.iter().copied() {
                        let target = weak.clone();
                        menu = menu.item(
                            PopupMenuItem::new(field.label())
                                .checked(field == current)
                                .on_click(move |_, _, cx| {
                                    let _ =
                                        target.update(cx, |s, cx| s.change_order(field, false, cx));
                                }),
                        );
                    }
                }
                menu
            });
        let mut control = row().gap(px(3.)).child(picker);
        if current != Field::Relevance {
            control = control.child(
                button(
                    cx,
                    "sort-direction",
                    "",
                    if descending { "↓" } else { "↑" },
                    true,
                    move |s, _, cx| s.change_order(current, !s.l.flip, cx),
                )
                .text_size(px(16.)),
            );
        }
        control.into_any_element()
    }
    pub(super) fn metric_label(&self, item: &Item, field: Field, compact: bool) -> Option<String> {
        let rank = if field == Field::Rank {
            self.links
                .listing_key(item)
                .and_then(|k| self.ranks.get(&k).copied())
        } else {
            None
        };
        let v = self.links.card(item, field).annotation(field, rank)?;
        let label = match field {
            Field::Downloads | Field::Likes | Field::Views | Field::Votes | Field::Rating => {
                v.split_once(' ').map(|(a, _)| a).unwrap_or(&v)
            }
            _ => &v,
        };
        if field == Field::Rating {
            return Some(format!("★ {label} / 5"));
        }
        if !compact || label == v {
            return Some(label.to_owned());
        }
        let mark = match field {
            Field::Downloads => "↓",
            Field::Likes => "♡",
            Field::Votes => "votes",
            Field::Views => "views",
            _ => return Some(label.to_owned()),
        };
        Some(if mark.len() >= 5 {
            format!("{label} {mark}")
        } else {
            format!("{mark} {label}")
        })
    }
    pub(super) fn rate(&self, a: &Arc<Asset>, cx: &mut C) -> Div {
        let mut row = row().gap(px(3.)).child(small("My rating").w(px(67.)));
        for star in 1..=5_u8 {
            let id = a.id.clone();
            let was = a.rating;
            let rev = a.revision;
            let set = was >= star;
            row = row.child(
                button(
                    cx,
                    format!("rating-{star}"),
                    "",
                    if set { "★" } else { "☆" },
                    set,
                    move |s, _, _| {
                        s.edit(
                            id.clone(),
                            Edit {
                                rating: Some(if was == star { 0 } else { star }),
                                expected_revision: Some(rev),
                                ..Default::default()
                            },
                        )
                    },
                )
                .text_size(px(17.))
                .px(px(6.)),
            );
        }
        row
    }
}
