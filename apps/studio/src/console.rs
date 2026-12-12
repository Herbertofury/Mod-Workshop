use super::*;
use mw_sdk::command::{self, Stop};

pub struct Console {
    pub tool: String,
    pub args: Entity<InputState>,
    pub folder: PathBuf,
    pub output: String,
    pub stop: Option<Stop>,
    pub status: String,
    pub folded: bool,
}
impl Console {
    pub fn new(w: &mut Window, cx: &mut Context<Studio>) -> Self {
        Self {
            tool: String::new(),
            args: input(w, cx, "Arguments or JSON string array", String::new()),
            folder: mw_sdk::config().join("Tool output"),
            output: String::new(),
            stop: None,
            status: String::new(),
            folded: false,
        }
    }
    fn append(&mut self, line: &str) {
        self.output.push_str(line);
        const LIMIT: usize = 64 * 1024;
        if self.output.len() > LIMIT {
            let start = self.output.ceil_char_boundary(self.output.len() - LIMIT);
            self.output.drain(..start);
        }
    }
}
impl Drop for Console {
    fn drop(&mut self) {
        if let Some(stop) = &self.stop {
            stop.request()
        }
    }
}
impl Studio {
    pub fn choose_command(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        if self.console.stop.is_some() {
            self.status = "Finish or stop the current command first".into();
            self.console.folded = false;
            return;
        }
        let Ok(tool) = self.desk.tools.tool(&id) else {
            return;
        };
        let probe = tool.probe.clone().unwrap_or_default();
        self.console.tool = id;
        self.console.status = "Ready".into();
        self.console.output.clear();
        self.console.folded = false;
        self.console.args.update(cx, |i, cx| {
            i.set_value(probe, w, cx);
            i.focus(w, cx)
        });
    }
    pub fn run_command(&mut self, cx: &mut Context<Self>) {
        if self.console.stop.is_some() {
            return;
        }
        let Ok(tool) = self.desk.tools.tool(&self.console.tool).cloned() else {
            return;
        };
        let args = match command::arguments(self.console.args.read(cx).value().as_ref()) {
            Ok(args) => args,
            Err(e) => {
                self.console.status = e;
                return;
            }
        };
        let folder = self.console.folder.clone();
        let tx = self.tx.clone();
        let stop = Stop::default();
        self.console.output.clear();
        self.console.status = "Running".into();
        self.console.stop = Some(stop.clone());
        self.status = format!("{}  /  Running", tool.id);
        std::thread::spawn(move || {
            let result = std::fs::create_dir_all(&folder)
                .map_err(msg)
                .and_then(|()| {
                    command::run(&tool, &args, &folder, stop, |output| {
                        let output = output.to_string();
                        post(&tx, move |s, _| s.console.append(&output));
                    })
                });
            post(&tx, move |s, _| {
                s.console.status = result
                    .map(|v| format!("Exit code {v}"))
                    .unwrap_or_else(|e| e);
                s.status = format!("{}  /  {}", tool.id, s.console.status);
                s.console.stop = None;
            });
        });
    }
}
