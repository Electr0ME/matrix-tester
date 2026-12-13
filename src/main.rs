#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod device;
mod layout;
mod tester;
mod ui;
mod vial;
#[cfg(test)]
mod vial_samples;

use anyhow::Result;
use gpui::{prelude::*, *};
use std::{sync::mpsc, thread};

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let preview = if args.next().as_deref() == Some(std::ffi::OsStr::new("--preview")) {
        let bytes = match args.next() {
            Some(path) => std::fs::read(path)?,
            None => include_bytes!("../examples/compact.json").to_vec(),
        };
        let bits = args
            .next()
            .map(|s| s.to_string_lossy().parse())
            .transpose()?
            .unwrap_or(0);
        Some(layout::Layout::parse(
            &serde_json::from_slice(&bytes)?,
            bits,
        )?)
    } else {
        None
    };
    let (commands, rx) = mpsc::channel();
    let (tx, events) = async_channel::unbounded();
    let worker = preview
        .is_none()
        .then(|| thread::spawn(move || device::run(rx, tx)));
    let stop = commands.clone();
    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(940.), px(488.)), cx);
        cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Matrix Tester".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(560.), px(330.))),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| ui::View::new(window, cx, commands, events, preview)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    let _ = stop.send(device::Command::Quit);
    if let Some(worker) = worker {
        let _ = worker.join();
    }
    Ok(())
}
