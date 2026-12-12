use crate::Result;
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

#[derive(Default, PartialEq, Eq, Debug, Copy, Clone)]
enum Mode {
    #[default]
    Running,
    Paused,
    Cancelled,
    Suspended,
}

#[derive(Default, Debug)]
struct State {
    mode: Mutex<Mode>,
    signal: Condvar,
    reused: AtomicU64,
    max_bytes: Option<u64>,
    max_duration: Option<Duration>,
}

/// A shared handle for one acquisition. Pause and cancellation are observed
/// between reads. Cancel also wakes a paused worker and cannot be undone.
#[derive(Clone, Default, Debug)]
pub struct TransferControl(Arc<State>);
impl TransferControl {
    /// Optional caller-defined job budget. Bytes include all dependencies.
    /// Deliberate user pauses do not count toward active time.
    pub fn with_limits(max_bytes: u64, max_duration: Duration) -> Self {
        Self(Arc::new(State {
            max_bytes: Some(max_bytes),
            max_duration: Some(max_duration),
            ..Default::default()
        }))
    }
    pub(super) fn budget(&self, bytes: u64, active: Duration) -> Result<()> {
        if self.0.max_bytes.is_some_and(|n| bytes > n) {
            return Err("Selected files exceed this job's byte allowance".into());
        }
        if self.0.max_duration.is_some_and(|limit| active >= limit) {
            return Err("Transfer exceeded its active time allowance".into());
        }
        Ok(())
    }
    fn mode(&self) -> std::sync::MutexGuard<'_, Mode> {
        self.0.mode.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn change(&self, mode: Mode) {
        let mut state = self.mode();
        if !matches!(*state, Mode::Cancelled | Mode::Suspended) {
            *state = mode;
            self.0.signal.notify_all()
        }
    }

    pub fn pause(&self) {
        self.change(Mode::Paused)
    }
    pub fn resume(&self) {
        self.change(Mode::Running)
    }
    pub fn cancel(&self) {
        self.change(Mode::Cancelled)
    }
    /// Terminal stop for shutdown. A checkpointed job keeps its verified
    /// prefix for a new invocation with a fresh control handle.
    pub fn suspend(&self) {
        self.change(Mode::Suspended)
    }
    pub fn is_suspended(&self) -> bool {
        *self.mode() == Mode::Suspended
    }
    pub fn is_paused(&self) -> bool {
        *self.mode() == Mode::Paused
    }
    pub fn is_cancelled(&self) -> bool {
        *self.mode() == Mode::Cancelled
    }
    /// Bytes of the most recent validated prefix retained on a successful
    /// partial response. Zero for an ordinary or safely restarted transfer.
    pub fn resumed_bytes(&self) -> u64 {
        self.0.reused.load(Ordering::Relaxed)
    }

    pub(super) fn resumed(&self, bytes: u64) {
        self.0.reused.store(bytes, Ordering::Relaxed)
    }
    pub(super) fn wait(&self) -> Result<()> {
        let state = self
            .0
            .signal
            .wait_while(self.mode(), |m| *m == Mode::Paused)
            .unwrap_or_else(|e| e.into_inner());
        if *state == Mode::Cancelled {
            Err("Download cancelled".into())
        } else if *state == Mode::Suspended {
            Err("Download suspended".into())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    #[test]
    fn cooperative_pause_resume_and_terminal_cancel() {
        let control = TransferControl::default();
        control.pause();
        let (tx, rx) = channel();
        let worker = control.clone();
        let handle = std::thread::spawn(move || tx.send(worker.wait()).unwrap());
        assert!(rx.recv_timeout(Duration::from_millis(30)).is_err());
        control.resume();
        assert_eq!(rx.recv_timeout(Duration::from_secs(1)).unwrap(), Ok(()));
        handle.join().unwrap();
        control.pause();
        let worker = control.clone();
        let handle = std::thread::spawn(move || worker.wait());
        control.cancel();
        control.resume();
        assert!(control.is_cancelled() && !control.is_paused());
        assert!(handle.join().unwrap().is_err());
    }
}
