//! Human review for remote actions and local filing of public bookmarks.
use super::*;
use mw_sdk::account_sync::{self, Action, Plan};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Review {
    // A serial invalidates an unfinished preview when the user navigates.
    serial: u64,
    pub(super) plan: Option<Plan>,
    busy: bool,
    notice: String,
}
impl Review {
    pub(super) fn cancel(&mut self) {
        self.serial = self.serial.wrapping_add(1);
        self.plan = None;
        self.notice.clear();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Row {
    Item(usize),
    Group(String, usize),
}
pub(super) fn rows(
    records: &[Record],
    search: &str,
    kind: Option<Kind>,
    group: Option<&str>,
) -> Vec<Row> {
    let mut groups = BTreeMap::<String, (String, usize, bool)>::new();
    let mut out = Vec::new();
    for (index, r) in records.iter().enumerate() {
        if !r.saved && !r.conflict {
            continue;
        }
        let e = &r.entry;
        let matches = search.is_empty()
            || e.title.to_lowercase().contains(search)
            || e.id.to_lowercase().contains(search)
            || e.url.to_lowercase().contains(search);
        if kind == Some(Kind::Collection) && r.saved {
            for name in &e.collections {
                let key = name.to_lowercase();
                let show = matches || key.contains(search);
                let t = groups
                    .entry(key)
                    .or_insert_with(|| (name.clone(), 0, false));
                t.1 += 1;
                t.2 |= show;
            }
        }
        if kind.is_some_and(|k| e.kind != k) {
            continue;
        }
        if let Some(g) = group
            && !e.collections.iter().any(|c| c.eq_ignore_ascii_case(g))
        {
            continue;
        }
        if matches
            || e.collections
                .iter()
                .any(|c| c.to_lowercase().contains(search))
        {
            out.push(Row::Item(index));
        }
    }
    if groups.is_empty() {
        return out;
    }
    groups
        .into_values()
        .filter_map(|(g, n, show)| show.then_some(Row::Group(g, n)))
        .chain(out)
        .collect()
}
pub(super) fn source_key(e: &Entry) -> &str {
    let prefix = e.id.split('/').next().unwrap_or_default();
    if directory::route(prefix).is_some() {
        return prefix;
    }
    if let Ok(item) = online::manual_listing(&e.url)
        && let Some(site) = directory::route(&item.provider.id)
    {
        return &site.id;
    }
    if let Ok((key, _)) = online::identify_url(&e.url)
        && let Some(site) = directory::route(&key)
    {
        return &site.id;
    }
    let host = e
        .url
        .strip_prefix("https://")
        .and_then(|p| p.split('/').next())
        .unwrap_or_default();
    directory::all()
        .ok()
        .and_then(|rows| {
            rows.iter().find(|r| {
                !r.private
                    && r.home
                        .strip_prefix("https://")
                        .and_then(|p| p.split('/').next())
                        == Some(host)
            })
        })
        .map(|r| r.id.as_str())
        .unwrap_or_default()
}
fn account_target(raw: &str) -> (Action, String) {
    let value = raw
        .trim()
        .strip_prefix("https://github.com/")
        .unwrap_or(raw.trim())
        .trim_end_matches('/')
        .trim_start_matches('@');
    (
        if value.contains('/') {
            Action::Star
        } else {
            Action::Follow
        },
        value.to_owned(),
    )
}
fn updated_label(action: Action, state: bool) -> &'static str {
    match (action.kind(), state) {
        (Kind::Creator, true) => "Following",
        (Kind::Creator, false) => "Not following",
        (_, true) => "Starred",
        (_, false) => "Unstarred",
    }
}
impl Studio {
    pub(super) fn preview_account(&mut self, action: Action, target: String) {
        if self.saves.section != Section::GitHub || self.saves.review.busy {
            return;
        }
        self.saves.review.cancel();
        if target.is_empty() {
            self.saves.review.notice = "Enter a GitHub username or owner/repository.".into();
            return;
        }
        let epoch = self.epoch;
        let serial = self.saves.review.serial;
        let tx = self.tx.clone();
        let actor = self.saves.loaded.clone();
        self.saves.review.notice = "Checking the active GitHub account and current state…".into();
        std::thread::spawn(move || {
            let result = (|| {
                let active = github_saves::active()?;
                if !actor.is_empty() && !actor.eq_ignore_ascii_case(&active) {
                    return Err(
                        "The active GitHub account changed. Reload before reviewing.".into(),
                    );
                }
                account_sync::preview(&active, action, &target)
            })();
            post(&tx, move |s, _| {
                if s.epoch != epoch
                    || s.saves.section != Section::GitHub
                    || serial != s.saves.review.serial
                {
                    return;
                }
                match result {
                    Err(e) => s.saves.review.notice = e,
                    Ok(plan) => {
                        s.saves.review.notice.clear();
                        s.saves.review.plan = Some(plan);
                    }
                }
            });
        });
    }
    fn confirm_account(&mut self, fingerprint: &str) {
        if self.saves.section != Section::GitHub || self.saves.review.busy {
            return;
        }
        let Some(plan) = self.saves.review.plan.as_ref() else {
            return;
        };
        if plan.fingerprint != fingerprint {
            return;
        }
        if let Err(e) = plan.check_approval(fingerprint) {
            self.saves.review.plan = None;
            self.saves.review.notice = e;
            return;
        }
        let plan = self.saves.review.plan.take().unwrap();
        self.saves.review.busy = true;
        self.saves.review.notice = "Verifying the approved change with GitHub…".into();
        let (tx, root, epoch, serial) = (
            self.tx.clone(),
            self.root(),
            self.epoch,
            self.saves.review.serial,
        );
        std::thread::spawn(move || {
            let result = account_sync::apply(&root, &plan, &plan.fingerprint);
            post(&tx, move |s, _| {
                s.saves.review.busy = false;
                if s.epoch != epoch
                    || s.saves.review.serial != serial
                    || s.saves.section != Section::GitHub
                {
                    s.status =
                        "GitHub review ended. Check the active profile before repeating a change."
                            .into();
                    return;
                }
                match result {
                    Ok(receipt) => {
                        if receipt.local_updated {
                            s.read_saves(false)
                        }
                        s.saves.review.notice = receipt.note;
                    }
                    Err(e) => s.saves.review.notice = e,
                }
            })
        });
    }
    pub(super) fn github_controls(&self, cx: &mut C) -> Div {
        let review = &self.saves.review;
        let mut bar = col().px(px(18.)).pb(px(10.)).flex_shrink_0().gap(px(6.));
        if let Some(plan) = review.plan.as_ref() {
            let approval = plan.fingerprint.clone();
            let action = plan.action;
            let t = plan.expires_at % 86400;
            let expiry = format!("{:02}:{:02}:{:02} UTC", t / 3600, t / 60 % 60, t % 60);
            let detail = format!(
                "@{}   /   {}  →  {}   ·   Review expires at {}",
                plan.login,
                updated_label(action, plan.current),
                updated_label(action, plan.desired),
                expiry
            );
            let verb = if plan.current == plan.desired {
                "Refresh local copy".into()
            } else {
                format!("Confirm {action}")
            };
            return bar.child(
                col()
                    .bg(rgb(SURFACE))
                    .p(px(12.))
                    .gap(px(5.))
                    .child(
                        row()
                            .child(self.source_icon("github", 19.))
                            .child(
                                line(plan.url.clone())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .flex_1(),
                            )
                            .child(button(
                                cx,
                                "dismiss-remote",
                                "x",
                                "Cancel",
                                false,
                                |s, _, _| s.saves.review.cancel(),
                            ))
                            .child(primary(button(
                                cx,
                                "approve-remote",
                                "check",
                                verb,
                                false,
                                move |s, _, _| s.confirm_account(&approval),
                            ))),
                    )
                    .child(line(detail))
                    .child(small(format!("Review ID   {}", plan.fingerprint))),
            );
        }
        if !review.busy {
            bar = bar.child(
                row()
                    .child(self.source_icon("github", 18.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child(Input::new(&self.saves.target).cleanable(true)),
                    )
                    .child(button(
                        cx,
                        "propose-remote",
                        "eye",
                        "Review star or follow",
                        false,
                        |s, _, cx| {
                            let (action, target) = account_target(&s.saves.target.read(cx).value());
                            s.preview_account(action, target)
                        },
                    )),
            );
        }
        if !review.notice.is_empty() {
            bar = bar.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(GOLD))
                    .child(review.notice.clone()),
            );
        }
        bar
    }
    pub(super) fn group_row(&self, name: &str, count: usize, cx: &mut C) -> Div {
        let name = name.to_owned();
        row()
            .w_full()
            .h(px(55.))
            .px(px(18.))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(glyph("folder").size(px(19.)).text_color(rgb(GOLD)))
            .child(
                line(name.clone())
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(small(format!("{count} saved")))
            .child(button(
                cx,
                format!("browse-{name}"),
                "chevron-right",
                "Browse",
                false,
                move |s, w, cx| {
                    s.saves.group = Some(name.clone());
                    s.saves.kind = None;
                    s.saves.search.clear();
                    s.saves
                        .filter
                        .update(cx, |field, cx| field.set_value("", w, cx));
                    s.saves.reindex();
                },
            ))
    }
    pub(super) fn membership_controls(&self, cx: &mut C) -> Option<Div> {
        let r = self.saves.edit.as_ref()?;
        let add = r.clone();
        let mut editor = col()
            .flex_shrink_0()
            .px(px(18.))
            .pb(px(8.))
            .gap(px(6.))
            .child(
                row()
                    .child(glyph("folder-plus"))
                    .child(line(r.entry.title.clone()).flex_1())
                    .child(
                        div()
                            .w(px(235.))
                            .child(Input::new(&self.saves.collection).cleanable(true)),
                    )
                    .child(primary(button(
                        cx,
                        "group-add",
                        "plus",
                        "Add",
                        false,
                        move |s, w, cx| {
                            let name = s.saves.collection.read(cx).value().trim().to_owned();
                            if name.is_empty() {
                                s.saves.status = "Enter a collection name".into();
                                return;
                            }
                            s.saves
                                .collection
                                .update(cx, |i, cx| i.set_value("", w, cx));
                            s.member_change(add.clone(), name, true)
                        },
                    )))
                    .child(button(
                        cx,
                        "group-dismiss",
                        "x",
                        "Done",
                        false,
                        |s, _, _| s.saves.edit = None,
                    )),
            );
        if !r.entry.collections.is_empty() {
            let mut chips = row()
                .id("filed-in")
                .max_w_full()
                .overflow_x_scroll()
                .flex_shrink_0();
            for name in &r.entry.collections {
                let item = r.clone();
                let label = name.clone();
                chips = chips.child(
                    button(
                        cx,
                        format!("strip-{name}"),
                        "x",
                        label.clone(),
                        true,
                        move |s, _, _| s.member_change(item.clone(), label.clone(), false),
                    )
                    .max_w(px(220.)),
                );
            }
            editor = editor.child(chips)
        }
        Some(editor)
    }
    fn member_change(&mut self, item: Record, label: String, member: bool) {
        if self.saves.section != Section::Saved {
            return;
        }
        self.saves.edit = None;
        self.revise_save(move |store| {
            store
                .set_collection(
                    item.entry.kind,
                    &item.entry.id,
                    item.revision,
                    &label,
                    member,
                )
                .map(|_| ())
                .map_err(msg)
        })
    }
    pub(super) fn file_local(&mut self, entry: Entry) {
        self.work("Filing public bookmark…", move |lib| {
            Store::open(lib.root(), "local", "default")
                .map_err(msg)?
                .save_merged(entry)
                .map_err(msg)?;
            Ok("Filed under Accounts  /  Saved".into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Entry, Kind, Record, Row, account_target, rows};
    fn record(title: &str, labels: &[&str]) -> Record {
        Record {
            entry: Entry {
                title: title.into(),
                id: title.into(),
                kind: Kind::Favorite,
                url: String::new(),
                collections: labels.iter().map(|s| s.to_string()).collect(),
            },
            saved: true,
            conflict: false,
            pending: false,
            remote: None,
            revision: 1,
        }
    }
    #[test]
    fn virtual_collections_keep_remote_collections_and_skip_removals() {
        let mut data = vec![
            record("sea", &["Coast", "Outdoor"]),
            record("sand", &["coast"]),
            record("hidden", &["Gone"]),
            record("From site", &[]),
        ];
        data[2].saved = false;
        data[3].entry.kind = Kind::Collection;
        assert_eq!(
            rows(&data, "", Some(Kind::Collection), None),
            vec![
                Row::Group("Coast".into(), 2),
                Row::Group("Outdoor".into(), 1),
                Row::Item(3)
            ]
        );
        assert_eq!(
            rows(&data, "sand", Some(Kind::Collection), None),
            vec![Row::Group("Coast".into(), 2)]
        );
        assert_eq!(
            rows(&data, "", None, Some("Coast")),
            vec![Row::Item(0), Row::Item(1)]
        );
    }
    #[test]
    fn account_reviews_disambiguate_people_and_repositories() {
        assert_eq!(account_target("@sample"), (Action::Follow, "sample".into()));
        assert_eq!(
            account_target("https://github.com/example/demo/"),
            (Action::Star, "example/demo".into())
        );
    }
}
