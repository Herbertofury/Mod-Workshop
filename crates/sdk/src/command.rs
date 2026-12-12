//! Foreground workstation jobs requested by a person. This API is deliberately
//! separate from the scoped agent service and does not invoke a command shell.
use crate::{
    Result, msg,
    tools::{Tool, app_command},
    worker,
};
use std::{
    io::Read,
    path::Path,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(Clone, Default)]
pub struct Stop(Arc<AtomicBool>);
impl Stop {
    pub fn request(&self) {
        self.0.store(true, Ordering::Release);
    }
    fn requested(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Split an editable argument line. Paths retain literal Windows backslashes.
/// A JSON string array can express empty arguments and embedded quotes exactly.
pub fn arguments(text: &str) -> Result<Vec<String>> {
    if text.trim_start().starts_with('[') {
        let args: Vec<String> =
            serde_json::from_str(text).map_err(|_| "Use a JSON array of argument strings")?;
        return Ok(args);
    }
    let mut quote = None;
    let mut started = false;
    let mut args = vec![];
    let mut arg = String::new();
    for ch in text.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => arg.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                started = true
            }
            None if ch.is_whitespace() => {
                if started {
                    args.push(std::mem::take(&mut arg));
                    started = false;
                }
            }
            None => {
                started = true;
                arg.push(ch);
            }
        }
    }
    if quote.is_some() {
        return Err("Close the quoted argument or use a JSON string array".into());
    }
    if started {
        args.push(arg)
    }
    Ok(args)
}
fn pump(
    mut input: impl Read + Send + 'static,
    tx: mpsc::SyncSender<Vec<u8>>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        while let Ok(n) = input.read(&mut buffer) {
            if n == 0 || tx.send(buffer[..n].to_vec()).is_err() {
                break;
            }
        }
    })
}

/// Use on a worker thread. Stream combined stdout and stderr in bounded chunks.
/// No command history or logs are persisted. Use the terminal CLI for real stdin.
pub fn run(
    tool: &Tool,
    args: &[String],
    cwd: &Path,
    stop: Stop,
    mut display: impl FnMut(&str),
) -> Result<i32> {
    let path = tool.checked(false)?;
    if stop.requested() {
        return Err("Stopped".into());
    }
    let mut child = app_command(&path)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(worker::supervise)
        .map_err(msg)?;
    let (tx, rx) = mpsc::sync_channel(48);
    let output = pump(child.stdout.take().ok_or("No output stream")?, tx.clone());
    let errors = pump(child.stderr.take().ok_or("No error stream")?, tx);
    let mut terminated = None;
    let mut pending = Vec::new();
    let mut last = std::time::Instant::now();
    loop {
        if stop.requested() {
            return Err("Stopped by user".into());
        }
        let mut disconnected = false;
        match rx.recv_timeout(Duration::from_millis(25)) {
            Ok(bytes) => pending.extend_from_slice(&bytes),
            Err(mpsc::RecvTimeoutError::Disconnected) => disconnected = true,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if !pending.is_empty()
            && (last.elapsed() >= Duration::from_millis(100)
                || pending.len() >= 256 * 1024
                || disconnected)
        {
            display(&String::from_utf8_lossy(&pending));
            pending.clear();
            last = std::time::Instant::now();
        }
        if terminated.is_none()
            && let Some(code) = child.try_wait().map_err(msg)?
        {
            terminated = Some((code.code().unwrap_or(1), std::time::Instant::now()));
        }
        if let Some((code, at)) = terminated
            && (disconnected || at.elapsed() > Duration::from_secs(2))
        {
            if !pending.is_empty() {
                display(&String::from_utf8_lossy(&pending))
            }
            if disconnected {
                let _ = output.join();
                let _ = errors.join();
            }
            return Ok(code);
        }
        if disconnected {
            std::thread::sleep(Duration::from_millis(35))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "manual qualification with registered workstation binaries"]
    fn pinned_console_and_controlled_stop() {
        let ws = crate::tools::Workstation::load().unwrap();
        let dir = std::env::current_dir().unwrap();
        for (id, arg, tag) in [
            ("ffmpeg", "-version", "ffmpeg version"),
            ("blender", "--version", "Blender"),
        ] {
            let mut observed = String::new();
            let code = run(
                ws.tool(id).unwrap(),
                &[arg.into()],
                &dir,
                Stop::default(),
                |s| observed.push_str(s),
            )
            .unwrap();
            assert_eq!(code, 0);
            assert!(observed.contains(tag));
            eprintln!(
                "console ok: {}",
                observed.lines().next().unwrap_or_default()
            );
        }
        let flag = Stop::default();
        let now = std::time::Instant::now();
        let args = arguments(
            "-nostdin -hide_banner -re -f lavfi -i sine=frequency=440:duration=8 -f null -",
        )
        .unwrap();
        let result = run(
            ws.tool("ffmpeg").unwrap(),
            &args,
            &dir,
            flag.clone(),
            |_| flag.request(),
        );
        assert!(result.unwrap_err().contains("Stopped by user"));
        assert!(now.elapsed() < Duration::from_secs(5));
        eprintln!(
            "cancelled bounded synthetic media job in {} ms",
            now.elapsed().as_millis()
        );
    }

    #[test]
    fn exact_arguments_without_shell_expansion() {
        assert_eq!(
            arguments(r#"--file "J:\My Tools\wood #1.png" '' "a b" a&b $HOME *"#).unwrap(),
            [
                "--file",
                r"J:\My Tools\wood #1.png",
                "",
                "a b",
                "a&b",
                "$HOME",
                "*"
            ]
        );
        assert_eq!(
            arguments(r#"["--title","a\"b",""]"#).unwrap(),
            ["--title", "a\"b", ""]
        );
        assert!(arguments("unfinished '").is_err());
        assert!(arguments("[1]").is_err());
    }
}
