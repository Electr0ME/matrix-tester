//! Visual regression check using the same offline View and GPUI canvas as --preview.
use super::{BG, LINE, MUTED, TEXT, View};
use crate::layout::Layout;
use crate::vial_samples::definition;
use gpui::{
    Bounds, Context, Entity, FontWeight, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, relative, rgb, size,
};

struct Gallery(Vec<(&'static str, Entity<View>)>);

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut grid = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .font_family("Segoe UI")
            .text_color(rgb(TEXT))
            .text_size(px(14.));
        for (i, row) in self.0.chunks(2).enumerate() {
            let mut line = div()
                .flex()
                .flex_1()
                .min_h_0()
                .border_color(rgb(LINE))
                .when(i > 0, |s| s.border_t_1());
            for (j, (name, view)) in row.iter().enumerate() {
                let v = view.read(cx);
                let width = if i == 3 { [0.76, 0.24][j] } else { 0.5 };
                line = line.child(
                    div()
                        .flex()
                        .flex_col()
                        .w(relative(width))
                        .px(px(24.))
                        .py(px(13.))
                        .gap(px(10.))
                        .when(j == 1, |s| s.border_l_1().border_color(rgb(LINE)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(*name))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(MUTED))
                                        .child(format!("{} keys", v.tester.progress().1)),
                                ),
                        )
                        .child(div().flex_1().min_h_0().child(v.keyboard())),
                );
            }
            grid = grid.child(line);
        }
        grid
    }
}

#[test]
#[ignore = "Opens a GPUI window for visual comparison. Close it to end the test."]
fn vial_gallery() {
    gpui_platform::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(1060.), px(800.)), cx);
        cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Matrix Tester  ·  Vial layouts".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                let mut examples = vec![];
                for (id, bits, name) in [
                    ("alice", 0, "TGR Alice"),
                    ("corne", 0, "Corne"),
                    ("ergodox", 0, "ErgoDox EZ"),
                    ("planck", 0, "Planck rev7  /  MIT"),
                    ("dz60", 0, "DZ60  /  ANSI"),
                    ("dz60", 157, "DZ60  /  ISO + split space"),
                    ("q6-iso", 0, "Keychron Q6  /  ISO"),
                    ("q0", 0, "Keychron Q0"),
                ] {
                    let layout = Layout::parse(&definition(id), bits).unwrap();
                    let view = cx.new(|cx| {
                        View::new(
                            window,
                            cx,
                            std::sync::mpsc::channel().0,
                            async_channel::unbounded().1,
                            Some(layout),
                        )
                    });
                    examples.push((name, view));
                }
                cx.new(|_| Gallery(examples))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
