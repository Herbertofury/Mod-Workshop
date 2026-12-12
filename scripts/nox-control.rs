    // The upstream single-request protocol remains available. The opt-in mode
    // carries validated public navigation requests, never a browser profile dump.
    let mut managed_timer=None;
    if site {managed_timer=Some(workshop_site::configure(&window,close_requested.clone()));}
    else if managed {
        use std::io::BufRead;
        let (send,recv)=std::sync::mpsc::sync_channel::<String>(8);
        std::thread::spawn(move||{
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let Ok(request)=noxviola_core::host::HostLaunch::read_from(line.as_bytes()) else{break};
                if send.send(request.url).is_err(){break}
            }
        });
        let ctrl=controller.clone();let close=close_requested.clone();let weak=window.as_weak();
        let timer=slint::Timer::default();
        timer.start(slint::TimerMode::Repeated,std::time::Duration::from_millis(200),move||{
            match recv.try_recv(){
                Ok(url)=>{let result=ctrl.borrow_mut().open_tab_with_url(&url);
                    if result.is_ok() && let Some(w)=weak.upgrade(){sync_ui(&w,&ctrl.borrow())}},
                Err(std::sync::mpsc::TryRecvError::Disconnected)=>close.set(true),
                _=>{}
            }
        });
        managed_timer=Some(timer);
    }
