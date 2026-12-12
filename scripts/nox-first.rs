    let managed = std::env::args().nth(1).as_deref()==Some("--mw-public-pages-v1");
    let host_launch = if managed {
        use std::io::BufRead;
        let mut line=String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        Some(noxviola_core::host::HostLaunch::read_from(line.as_bytes())?)
    } else if std::env::args_os().nth(1).as_deref()
