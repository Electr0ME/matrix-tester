use crate::{
    device::{Command, Event},
    layout::{Layout, Switch},
    tester::Tester,
};
use gpui::{prelude::*, *};
use std::{rc::Rc, sync::mpsc::Sender};

const BG: u32 = 0x1e1e22;
const SURFACE: u32 = 0x252529;
const LINE: u32 = 0x34343a;
const TEXT: u32 = 0xe5e5ea;
const MUTED: u32 = 0xa0a0ad;
const IDLE: u32 = 0x414149;
const BLUE: u32 = 0x6ea8fe;
const GREEN: u32 = 0x59b58d;
const AMBER: u32 = 0xe6b673;

#[cfg(test)]
mod gallery;

pub struct View {
    layout: Rc<Layout>,
    placeholder: Rc<Layout>,
    tester: Tester,
    commands: Sender<Command>,
    online: bool,
    active: bool,
    preview: bool,
    combo: Vec<Switch>,
    remaining: Option<u8>,
    error: Option<String>,
    index: usize,
    count: usize,
}

impl View {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        commands: Sender<Command>,
        events: async_channel::Receiver<Event>,
        preview: Option<Layout>,
    ) -> Self {
        let placeholder = Rc::new(
            Layout::parse(
                &serde_json::from_str(include_str!("../examples/compact.json")).unwrap(),
                0,
            )
            .unwrap(),
        );
        let mut view = Self {
            layout: placeholder.clone(),
            placeholder,
            tester: Tester::default(),
            commands,
            online: false,
            active: window.is_window_active(),
            preview: preview.is_some(),
            combo: vec![],
            remaining: None,
            error: None,
            index: 0,
            count: 0,
        };
        if let Some(layout) = preview {
            view.event(Event::Ready(layout, vec![]));
        } else {
            let _ = view.commands.send(Command::Active(view.active));
            cx.observe_window_activation(window, |this, window, cx| {
                this.active = window.is_window_active();
                if !this.active {
                    this.tester.pause();
                }
                let _ = this.commands.send(Command::Active(this.active));
                cx.notify();
            })
            .detach();
            cx.spawn(async move |this, cx| {
                while let Ok(event) = events.recv().await {
                    if this
                        .update(cx, |view, cx| {
                            view.event(event);
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        view
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Waiting | Event::Error(_) => {
                self.online = false;
                self.layout = self.placeholder.clone();
                self.tester = Tester::default();
                self.combo.clear();
                self.remaining = None;
                self.error = if let Event::Error(e) = event {
                    Some(e)
                } else {
                    None
                };
            }
            Event::List(i, n) => {
                self.index = i;
                self.count = n;
            }
            Event::Ready(layout, combo) => {
                self.online = true;
                self.error = None;
                self.combo = combo;
                self.remaining = None;
                self.tester = Tester::new(&layout);
                self.layout = Rc::new(layout);
            }
            Event::Unlocking(n) => self.remaining = Some(n),
            Event::Unlocked => {
                self.combo.clear();
                self.remaining = None;
            }
            Event::Sample(matrix) if self.active => self.tester.sample(&matrix),
            // A foreground sample may already be queued when Windows takes focus.
            Event::Sample(matrix) | Event::ReleasesOnly(matrix) => {
                self.tester.releases_only(&matrix)
            }
        }
    }

    fn keyboard(&self) -> impl IntoElement {
        let layout = self.layout.clone();
        let colors: Vec<_> = layout
            .keys
            .iter()
            .map(|key| {
                if !self.online {
                    return 0x303036;
                }
                if self.combo.contains(&key.switch) {
                    return AMBER;
                }
                match self.tester.status(key.switch) {
                    (true, _) => BLUE,
                    (_, true) => GREEN,
                    _ => IDLE,
                }
            })
            .collect();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let unit = (width / layout.size.0).min(height / layout.size.1);
                if unit <= 0. {
                    return;
                }
                let left = bounds.origin.x + px((width - unit * layout.size.0) / 2.);
                let top = bounds.origin.y + px((height - unit * layout.size.1) / 2.);
                let inset = 2f32.min(unit * 0.056);
                for (key, color) in layout.keys.iter().zip(colors) {
                    let screen = |x: f32, y: f32| {
                        let (x, y) = key.transform(x / unit, y / unit);
                        point(left + px(x * unit), top + px(y * unit))
                    };
                    for rect in &key.rects {
                        let (x, y) = (rect.x * unit + inset, rect.y * unit + inset);
                        let (r, b) = (
                            (rect.x + rect.w) * unit - inset,
                            (rect.y + rect.h) * unit - inset,
                        );
                        if r <= x || b <= y {
                            continue;
                        }
                        let d = 3f32.min((r - x).min(b - y) / 3.);
                        let mut path = PathBuilder::fill();
                        path.move_to(screen(x + d, y));
                        path.line_to(screen(r - d, y));
                        path.curve_to(screen(r, y + d), screen(r, y));
                        path.line_to(screen(r, b - d));
                        path.curve_to(screen(r - d, b), screen(r, b));
                        path.line_to(screen(x + d, b));
                        path.curve_to(screen(x, b - d), screen(x, b));
                        path.line_to(screen(x, y + d));
                        path.curve_to(screen(x + d, y), screen(x, y));
                        path.close();
                        if let Ok(path) = path.build() {
                            window.paint_path(path, rgb(color));
                        }
                    }
                }
            },
        )
        .size_full()
    }
}

fn legend(label: &'static str, color: u32) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(7.))
        .text_color(rgb(MUTED))
        .child(div().size(px(9.)).rounded(px(2.)).bg(rgb(color)))
        .child(label)
}

fn button(id: &'static str, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(30.))
        .px(px(12.))
        .rounded(px(5.))
        .bg(rgb(0x323238))
        .border_1()
        .border_color(rgb(0x424249))
        .text_color(rgb(TEXT))
        .text_size(px(13.))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x41414a)))
        .active(|s| s.bg(rgb(0x29292f)))
        .child(label.into())
}

impl Render for View {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (passed, total) = self.tester.progress();
        let ratio = passed as f32 / total.max(1) as f32;
        let locked = !self.combo.is_empty();
        let (status, dot) = if self.preview {
            ("Layout preview", BLUE)
        } else if self.error.is_some() {
            ("Retrying", AMBER)
        } else if !self.online {
            ("Waiting for USB", MUTED)
        } else if !self.active {
            ("Paused", MUTED)
        } else if locked {
            ("Locked", AMBER)
        } else if passed == total {
            ("Complete", GREEN)
        } else {
            ("Connected", GREEN)
        };
        let title = if self.online {
            self.layout.name.clone()
        } else if self.error.is_some() {
            "Unable to read keyboard".into()
        } else {
            "Connect a Vial keyboard".into()
        };
        let mut header = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .h(px(64.))
            .flex_none()
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(18.))
                    .child(title),
            );
        if self.count > 1 {
            header = header.child(
                button(
                    "next",
                    format!("Next device  {}/{}", self.index + 1, self.count),
                )
                .on_click(cx.listener(|this, _, _, _| {
                    let _ = this.commands.send(Command::Next);
                })),
            );
        }
        if locked && self.remaining.is_none() {
            header = header.child(button("unlock", "Unlock").on_click(cx.listener(
                |this, _, _, _| {
                    let _ = this.commands.send(Command::Unlock);
                },
            )));
        } else if self.online && !locked && !self.preview {
            header = header.child(button("reset", "Reset").on_click(cx.listener(
                |this, _, _, cx| {
                    this.tester.reset();
                    cx.notify();
                },
            )));
        }
        let progress_border = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(2.))
            .bg(rgb(LINE))
            .child(div().h_full().w(relative(ratio)).bg(rgb(GREEN)));
        let mut footer = div()
            .relative()
            .flex()
            .items_center()
            .gap(px(9.))
            .px(px(28.))
            .h(px(32.))
            .flex_none()
            .bg(rgb(SURFACE))
            .text_color(rgb(MUTED))
            .text_size(px(12.))
            .child(progress_border)
            .child(div().size(px(7.)).rounded_full().bg(rgb(dot)))
            .child(status);
        let message = if let Some(err) = &self.error {
            err.clone()
        } else if locked {
            let missing = self
                .combo
                .iter()
                .any(|s| !self.layout.keys.iter().any(|k| k.switch == *s));
            if missing {
                format!("Unlock keys (row, col)  {:?}", self.combo)
            } else if let Some(left) = self.remaining {
                format!(
                    "Hold the highlighted keys together  ·  {:.1} s",
                    left as f32 * 0.11
                )
            } else {
                "Select Unlock, then hold the highlighted keys together".into()
            }
        } else if self.preview {
            format!("{total} keys")
        } else if self.online {
            "System shortcuts are active".into()
        } else {
            "Listening for Vial devices".into()
        };
        footer = footer
            .child(div().w(px(1.)).h(px(12.)).mx(px(5.)).bg(rgb(0x484850)))
            .child(div().flex_1().truncate().child(message))
            .child("Vial");
        let summary = div()
            .flex()
            .items_center()
            .gap(px(18.))
            .h(px(36.))
            .flex_none()
            .child(legend("Untested", IDLE))
            .child(legend("Pressed", BLUE))
            .child(legend("Tested", GREEN))
            .child(div().flex_1())
            .when(self.online, |bar| {
                bar.child(
                    div()
                        .text_color(rgb(MUTED))
                        .child(format!("{passed} / {total}")),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if passed == total { GREEN } else { TEXT }))
                        .child(format!("{}%", passed * 100 / total.max(1))),
                )
            });
        div()
            .size_full()
            .flex()
            .flex_col()
            .font_family("Segoe UI")
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_size(px(13.))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px(px(32.))
                    .pt(px(6.))
                    .pb(px(4.))
                    .child(header)
                    .child(div().flex_1().min_h_0().py(px(14.)).child(self.keyboard()))
                    .child(summary),
            )
            .child(footer)
    }
}
