mod media;
use std::{
    env,
    fs::OpenOptions,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::{WebContext, WebViewBuilder};

fn main() {
    let mut args = env::args().skip(1);
    let mode = args.next().expect("loopback port or prepare");
    if mode == "prepare" {
        let root = PathBuf::from(args.next().expect("media folder"));
        std::fs::create_dir(&root).expect("new media directory");
        for (index, &(original, thumb)) in media::PAIRS.iter().enumerate() {
            for (kind, data) in [("thumbnail", thumb), ("asset", original)] {
                std::fs::write(root.join(format!("{kind}-{index}.jpg")), data).unwrap();
            }
        }
        return;
    }
    let port: u16 = mode.parse().unwrap();
    let profile = PathBuf::from(args.next().expect("new profile directory"));
    std::fs::create_dir(&profile).expect("require a fresh isolated profile");
    let mut phases = args.next().map(|file| {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(file)
            .expect("new phase log")
    });
    let events = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = events.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Lakomics · Gallery trial · WebView2")
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .build(&events)
        .unwrap();
    let mut context = WebContext::new(Some(profile));
    let url = format!("http://127.0.0.1:{port}/?view=assets");
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(&url)
        .with_navigation_handler(move |next| next == url)
        .with_ipc_handler(move |msg| {
            let _ = proxy.send_event(msg.into_body());
        })
        .build(&window)
        .unwrap();
    let timeout = Instant::now() + Duration::from_secs(165);
    events.run(move |event, _, control| {
        let _keep = (&window, &view);
        *control = ControlFlow::WaitUntil(timeout);
        match event {
            Event::UserEvent(value) => {
                if let Some(line) = value.strip_prefix("phase ") {
                    if let Some(log) = &mut phases {
                        writeln!(log, "{line}").expect("record phase");
                    }
                } else {
                    println!("{value}");
                    *control = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control = ControlFlow::Exit,
            _ if Instant::now() >= timeout => *control = ControlFlow::Exit,
            _ => {}
        }
    });
}
