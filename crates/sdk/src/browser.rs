//! Host-side lifetime control for the optional, pinned Noxviola Windows build.
//! The Workshop pipe sends public page requests only. No cookie access or login automation.
use super::*;
use std::{
    process::Stdio,
    time::{Duration, Instant},
};
#[derive(Default)]
pub struct Browser {
    child: Option<worker::Worker>,
}
impl Browser {
    pub fn navigate(&mut self, url: &str) -> Result<u32> {
        let page = url::Url::parse(url).map_err(msg)?;
        if page.scheme() != "https"
            || page.host_str().is_none()
            || !page.username().is_empty()
            || page.password().is_some()
            || page.fragment().is_some()
            || page.query_pairs().any(|(k, _)| k != "id")
            || url.len() > 2048
        {
            return Err(
                "Enter a public HTTPS page without credentials or signed parameters".into(),
            );
        }
        let root = config().join("browser-preview");
        fs::create_dir_all(&root).map_err(msg)?;
        let req = json!({"version":1,"consumer":"mod-workshop","profile":"public","data_root":root,"url":page.as_str()});
        if let Some(child) = &mut self.child
            && child.try_wait().map_err(msg)?.is_some()
        {
            self.child = None
        }
        if self.child.is_none() {
            let ws = tools::Workstation::load()?;
            let p = ws.tool("noxviola")?.checked(false)?;
            let child = tools::app_command(&p)
                .arg("--mw-public-pages-v1")
                .current_dir(root)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .and_then(worker::supervise)
                .map_err(msg)?;
            self.child = Some(child)
        }
        let child = self.child.as_mut().unwrap();
        let stream = child.stdin.as_mut().ok_or("Browser closed")?;
        writeln!(stream, "{req}").map_err(msg)?;
        stream.flush().map_err(msg)?;
        Ok(child.id())
    }
    pub fn close(&mut self) -> Result<()> {
        if let Some(mut child) = self.child.take() {
            drop(child.stdin.take());
            let start = Instant::now();
            loop {
                if let Some(status) = child.try_wait().map_err(msg)? {
                    return if status.success() {
                        Ok(())
                    } else {
                        Err(format!("Browser exited with {status}"))
                    };
                }
                if start.elapsed() > Duration::from_secs(12) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Browser exceeded the shutdown timeout".into());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        Ok(())
    }
}
impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_urls_are_not_host_requests() {
        for url in [
            "file:///C:/private",
            "http://example.org",
            "https://u:p@example.org/",
            "https://example.org/?token=private",
            "https://example.org/#secret",
        ] {
            let mut b = Browser::default();
            assert!(b.navigate(url).is_err());
            assert!(b.child.is_none())
        }
    }
}
