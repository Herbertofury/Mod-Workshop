//! A bounded set of network workers. Positions remain stable until every worker
//! has posted its terminal event, so progress can never land on a different job.
use super::*;
use online::TransferControl;
use std::time::Duration;

const LANES: usize = 3;
const MAX_PENDING: usize = 128;
pub struct Transfer {
    pub name: String,
    pub bytes: u64,
    pub total: Option<u64>,
    pub control: TransferControl,
    pub done: Option<Result<String>>,
    pub source: String,
    pub id: String,
    pub variant: String,
    pub started: Option<Instant>,
    paused_at: Option<Instant>,
    idle: Duration,
    pin: u64,
    pub recovered: bool,
}
impl Transfer {
    fn new(source: String, id: String, variant: String, name: String) -> Self {
        Self {
            name,
            bytes: 0,
            total: None,
            control: TransferControl::default(),
            done: None,
            source,
            id,
            variant,
            started: None,
            paused_at: None,
            idle: Duration::ZERO,
            pin: 0,
            recovered: false,
        }
    }
    pub fn pending(&self) -> bool {
        self.done.is_none()
    }
    pub fn speed(&self) -> u64 {
        let Some(t) = self.started else { return 0 };
        let dt = self
            .paused_at
            .unwrap_or_else(Instant::now)
            .saturating_duration_since(t)
            .saturating_sub(self.idle);
        (self.bytes as f64 / dt.as_secs_f64().max(0.1)) as u64
    }
    fn toggle(&mut self) {
        if self.control.is_paused() {
            self.control.resume();
            if let Some(t) = self.paused_at.take() {
                self.idle += t.elapsed()
            }
        } else {
            self.control.pause();
            if self.started.is_some() {
                self.paused_at = Some(Instant::now())
            }
        }
    }
    fn cancel(&mut self) {
        self.control.cancel();
        if self.started.is_none() {
            self.done = Some(Err("Cancelled".into()))
        }
    }
}
impl Drop for Transfer {
    fn drop(&mut self) {
        if self.pending() {
            self.control.suspend()
        }
    }
}
fn next(jobs: &[Transfer]) -> Option<usize> {
    if jobs
        .iter()
        .filter(|j| j.pending() && j.started.is_some())
        .count()
        >= LANES
    {
        return None;
    }
    jobs.iter()
        .enumerate()
        .filter(|(_, j)| {
            j.pending()
                && j.started.is_none()
                && !j.control.is_paused()
                && !j.control.is_cancelled()
        })
        .min_by_key(|(i, j)| (std::cmp::Reverse(j.pin), *i))
        .map(|(i, _)| i)
}
impl Studio {
    pub fn recover_jobs(&mut self) {
        let root = self.root();
        let epoch = self.epoch;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = mw_sdk::checkpoints(&root);
            post(&tx, move |s, _| {
                if s.epoch != epoch {
                    return;
                }
                let mut added = 0;
                match result {
                    Err(e) => s.status = format!("Saved jobs  /  {e}"),
                    Ok(items) => {
                        for row in items {
                            if s.jobs.iter().any(|j| {
                                j.source == row.source && j.id == row.id && j.variant == row.variant
                            }) {
                                continue;
                            }
                            let mut j = Transfer::new(row.source, row.id, row.variant, row.name);
                            j.bytes = row.bytes;
                            j.total = Some(row.total);
                            j.recovered = true;
                            j.control.pause();
                            s.jobs.push(j);
                            added += 1;
                        }
                    }
                }
                if added > 0 {
                    s.status = format!("{added} saved job(s)  /  Resume in Downloads")
                }
            });
        });
    }
    pub fn pause(&mut self, i: usize) {
        self.jobs[i].toggle();
        self.pump()
    }
    pub fn cancel(&mut self, i: usize) {
        let j = &self.jobs[i];
        if j.recovered && j.started.is_none() {
            let key = online::checkpoint_id(&j.source, &j.id, &j.variant);
            let dir = mw_sdk::checkpoints_dir(&self.root());
            self.work("Discarding saved transfer…", move |_| {
                online::discard_checkpoint(&dir, &key)?;
                Ok("Saved transfer cancelled".into())
            });
        }
        self.jobs[i].cancel();
        self.pump()
    }
    pub fn first(&mut self, i: usize) {
        self.jobs[i].pin = self.jobs.iter().map(|j| j.pin).max().unwrap_or_default() + 1;
        self.status = format!("Next in queue  ·  {}", self.jobs[i].name);
        self.pump()
    }
    pub fn retry(&mut self, i: usize) {
        let j = &self.jobs[i];
        self.download(
            j.source.clone(),
            j.id.clone(),
            j.variant.clone(),
            j.name.clone(),
        )
    }
    pub fn download(&mut self, source: String, id: String, variant: String, name: String) {
        if let Some((i, j)) =
            self.jobs.iter().enumerate().find(|(_, j)| {
                j.id == id && j.source == source && j.variant == variant && j.pending()
            })
        {
            if j.recovered && j.control.is_paused() {
                self.pause(i);
                return;
            }
            self.status = "This variant is already in the queue".into();
            return;
        }
        if self.jobs.iter().filter(|j| j.pending()).count() >= MAX_PENDING {
            self.status = "Queue is full. Finish or cancel a transfer first.".into();
            return;
        }
        if self.jobs.len() >= MAX_PENDING && self.jobs.iter().all(|j| !j.pending()) {
            let remove = self.jobs.len() - 32;
            self.jobs.drain(..remove);
        }
        self.status = format!("Queued  ·  {name}");
        self.jobs.push(Transfer::new(source, id, variant, name));
        self.pump()
    }
    fn pump(&mut self) {
        while let Some(idx) = next(&self.jobs) {
            let root = self.root();
            let tx = self.tx.clone();
            let job = &mut self.jobs[idx];
            job.started = Some(Instant::now());
            let (source, id, variant, control) = (
                job.source.clone(),
                job.id.clone(),
                job.variant.clone(),
                job.control.clone(),
            );
            self.status = format!("Downloading  ·  {}", job.name);
            std::thread::spawn(move || {
                let mut t = Instant::now();
                let result = mw_sdk::acquire_controlled(
                    &root,
                    &source,
                    &id,
                    &variant,
                    &control,
                    |bytes, total| {
                        if t.elapsed().as_millis() >= 100 || Some(bytes) == total {
                            t = Instant::now();
                            post(&tx, move |s, _| {
                                s.jobs[idx].bytes = bytes;
                                s.jobs[idx].total = total;
                            });
                        }
                        !control.is_cancelled()
                    },
                );
                post(&tx, move |s, cx| {
                    let result = match result {
                        Ok(a) => {
                            s.l.recent.retain(|id| id != &a.id);
                            s.l.recent.insert(0, a.id.clone());
                            s.l.recent.truncate(100);
                            s.save();
                            s.reload(cx);
                            Ok(format!("In library  ·  {}", a.name))
                        }
                        Err(_) if control.is_cancelled() => Err("Cancelled".to_string()),
                        Err(e) => Err(format!("Transfer stopped  ·  {e}")),
                    };
                    s.status = match &result {
                        Ok(s) | Err(s) => s.clone(),
                    };
                    s.jobs[idx].done = Some(result);
                    s.pump();
                });
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Transfer, next};
    use std::time::Instant;
    fn job() -> Transfer {
        Transfer::new("source".into(), "foo".into(), "v".into(), "Test".into())
    }
    #[test]
    fn queue_limits_priorities_and_pause() {
        let mut jobs: Vec<_> = (0..6).map(|_| job()).collect();
        jobs[3].pin = 1;
        assert_eq!(next(&jobs), Some(3));
        jobs[3].toggle();
        assert_eq!(next(&jobs), Some(0));
        for j in &mut jobs[..3] {
            j.started = Some(Instant::now())
        }
        assert_eq!(next(&jobs), None);
        jobs[2].done = Some(Ok("done".into()));
        assert_eq!(next(&jobs), Some(4));
        jobs[3].toggle();
        assert_eq!(next(&jobs), Some(3));
        jobs[3].cancel();
        assert_eq!(next(&jobs), Some(4));
        jobs[0].cancel();
        assert!(jobs[0].pending());
        let handle = jobs[1].control.clone();
        jobs[1].toggle();
        drop(jobs);
        assert!(handle.is_suspended());
    }
}
