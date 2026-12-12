    let managed = std::env::args().nth(1).as_deref()==Some("--mw-public-pages-v1");
    let site_flag = std::env::args().nth(1).unwrap_or_default();
    let site = matches!(site_flag.as_str(),"--mw-site-v1"|"--mw-site-fixture-v1");
    let host_launch = if site {
        Some(workshop_site::init(site_flag=="--mw-site-fixture-v1")?)
    }else if managed {
        use std::io::BufRead;
        let mut line=String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        Some(noxviola_core::host::HostLaunch::read_from(line.as_bytes())?)
    } else if std::env::args_os().nth(1).as_deref()
