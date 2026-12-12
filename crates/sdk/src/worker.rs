//! A finite application-owned process. Deliberate handoff to an independent
//! editor is separate so closing Workshop cannot discard a user's unsaved work.
#[cfg(windows)]
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::{
    io,
    ops::{Deref, DerefMut},
    process::Child,
};
pub struct Worker {
    child: Child,
    #[cfg(windows)]
    _job: OwnedHandle,
}
impl Deref for Worker {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.child
    }
}
impl DerefMut for Worker {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
#[cfg(windows)]
fn job_for(child: &Child) -> io::Result<OwnedHandle> {
    use windows_sys::Win32::System::JobObjects::*;
    // SAFETY: this unnamed handle belongs only to this caller. The structure
    // contains no pointers on input and has the exact Win32 type and size. The
    // borrowed process handle outlives the synchronous assignment.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        let handle = OwnedHandle::from_raw_handle(job);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(job, child.as_raw_handle()) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(handle)
    }
}
pub fn supervise(child: Child) -> io::Result<Worker> {
    #[cfg(windows)]
    let job = match job_for(&child) {
        Ok(job) => job,
        Err(err) => {
            let mut child = child;
            let _ = child.kill();
            let _ = child.wait();
            return Err(err);
        }
    };
    Ok(Worker {
        child,
        #[cfg(windows)]
        _job: job,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    #[test]
    fn parent_owns_worker_lifetime() {
        let mut child = supervise(
            Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "worker::tests::echo", "--ignored", "--nocapture"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        )
        .unwrap();
        let mut pipe = child.stdin.take().unwrap();
        assert!(child.try_wait().unwrap().is_none());
        drop(child);
        use std::io::Write;
        assert!(pipe.write_all(b"test after close").is_err())
    }
    #[test]
    #[ignore = "child process used by parent_owns_worker_lifetime"]
    fn echo() {
        let _ = io::copy(&mut io::stdin(), &mut io::stdout());
    }
}
