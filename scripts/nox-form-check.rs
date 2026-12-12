//! Compiled only into the qualification binary. One fresh, fixed, anonymous
//! sign-in screen. No keyboard, text, cookies API, parent window or user data.
use super::*;
use servo::{
    DeviceIntPoint, DeviceIntRect, DeviceIntSize, RenderingContext, SoftwareRenderingContext,
};
use std::{
    thread,
    time::{Duration, Instant},
};
pub fn run() -> Result<(), Box<dyn Error>> {
    let id = std::env::args().nth(2).ok_or("missing test")?;
    let host = match id.as_str() {
        "open3dlab" => "open3dlab.com",
        "sfmlab" => "sfmlab.com",
        "smutbase" => "smutba.se",
        _ => return Err("Unknown public fixture".into()),
    };
    let url = format!("https://{host}/accounts/login/");
    let root = std::env::current_dir()?.join("target/tmp");
    let temp = tempfile::Builder::new()
        .prefix("anonymous-test-")
        .tempdir_in(&root)?;
    if !talaria_servo::set_site(url.parse()?, false) {
        return Err("Unexpected site scope".into());
    }
    let (width, height) = (1216, 800);
    let context = Rc::new(
        SoftwareRenderingContext::new(dpi::PhysicalSize::new(width, height))
            .map_err(|_| "graphics context")?,
    );
    let wake = thread::current();
    let runtime = ServoRuntime::new(
        EventLoopWaker::new(move || wake.unpark()),
        temp.path().to_owned(),
    );
    let (tx, rx) = mpsc::channel::<TabEvent>();
    let controller = RefCell::new(BrowserController::from_session(
        noxviola_core::Session::default(),
    )?);
    let id = controller.borrow().active_tab_id();
    let view = runtime.create_web_view(context.clone(), &url, 1., id, tx)?;
    view.show();
    let begin = Instant::now();
    let mut ready = None;
    let mut screenshot = None;
    let mut count = 0;
    while begin.elapsed() < Duration::from_secs(24) {
        runtime.spin_event_loop();
        for event in rx.try_iter() {
            let id = event.tab_id();
            controller.borrow_mut().handle_event(id, event.into_event());
        }
        if view.paint_if_available() {
            let rect = DeviceIntRect::from_origin_and_size(
                DeviceIntPoint::zero(),
                DeviceIntSize::new(width as i32, height as i32),
            );
            screenshot = context.read_to_image(rect);
            count += 1;
        }
        let tabs = controller.borrow();
        let state = tabs.active_state();
        if !state.url().is_empty() && state.url() != url {
            return Err("Stop on any redirect".into());
        }
        if matches!(state.load_state(), LoadState::Loaded) {
            let loaded = ready.get_or_insert_with(Instant::now);
            if count > 0 && loaded.elapsed() > Duration::from_secs(3) {
                break;
            }
        }
        thread::park_timeout(Duration::from_millis(40));
    }
    if ready.is_none() {
        return Err("Site did not finish loading".into());
    }
    let pixels = screenshot.ok_or("No frames")?;
    let path = root.join(format!("{host}-empty-screen.png"));
    pixels.save(path)?;
    println!(
        "loaded {count} frames after {} ms",
        begin.elapsed().as_millis()
    );
    drop(view);
    drop(runtime);
    drop(context);
    Ok(())
}
