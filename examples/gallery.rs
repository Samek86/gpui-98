//! gpui-98 gallery: the approved mockup as a real, interactive app.
//!
//! Desktop scene (teal, taskbar) with a classic window inside. The combo
//! box switches color schemes; clicks update the status bar.

use std::rc::Rc;

use gpui_98::kit::base::input::InputState;
use gpui_98::kit::{
    App, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement, Render, Styled,
    WeakEntity, Window, div, point, prelude::FluentBuilder as _, px, size,
};
use gpui_98::prelude::*;
use gpui_98::{Label, Scheme, bevel::BevelStyle, bevel_overlay, metrics};

struct Gallery {
    scheme: Scheme,
    scheme_index: usize,
    tab: usize,
    classic: bool,
    animation: bool,
    icon_size: usize, // 0 large, 1 small
    list_selected: Option<usize>,
    ok_count: usize,
    status: String,
    progress: f32,
    input: Entity<InputState>,
}

impl Gallery {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value("C:\\WINDOWS\\Desktop", window, cx);
            state
        });
        Self {
            scheme: Scheme::CLASSIC,
            scheme_index: 0,
            tab: 0,
            classic: true,
            animation: false,
            icon_size: 0,
            list_selected: Some(0),
            ok_count: 0,
            status: "準備完了".to_string(),
            progress: 0.62,
            input,
        }
    }
}

fn clock_text() -> String {
    // JST (UTC+9) from SystemTime, no chrono dependency.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let jst = secs + 9 * 3600;
    let day = jst.rem_euclid(86_400);
    let (h, m) = (day / 3600, (day % 3600) / 60);
    let (ampm, h12) = if h < 12 {
        ("午前", if h == 0 { 12 } else { h })
    } else {
        ("午後", if h == 12 { 12 } else { h - 12 })
    };
    format!("{ampm} {h12}:{m:02}")
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = self.scheme;
        let maximized = window.is_maximized();
        let weak: WeakEntity<Self> = cx.entity().downgrade();
        let upd = |f: fn(&mut Gallery)| {
            let weak = weak.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |g, cx| {
                    f(g);
                    cx.notify();
                });
            }
        };

        let menus = vec![
            Menu::new(
                "&File",
                vec![
                    MenuItem::new("new", "新規(&N)"),
                    MenuItem::new("open", "開く(&O)..."),
                    MenuItem::separator(),
                    MenuItem::new("exit", "終了(&X)"),
                ],
            ),
            Menu::new(
                "&Edit",
                vec![
                    MenuItem::new("undo", "元に戻す(&U)").disabled(true),
                    MenuItem::new("copy", "コピー(&C)"),
                    MenuItem::new("paste", "貼り付け(&P)"),
                ],
            ),
            Menu::new(
                "&View",
                vec![
                    MenuItem::new("large", "大きいアイコン").checked(self.icon_size == 0),
                    MenuItem::new("small", "小さいアイコン").checked(self.icon_size == 1),
                ],
            ),
            Menu::new("&Help", vec![MenuItem::new("about", "バージョン情報(&A)")]),
        ];

        let page = match self.tab {
            1 => div()
                .flex()
                .flex_col()
                .gap(px(metrics::FIELD_ROW_GAP))
                .child(Label::new(
                    format!("配色: {} ({} 種類)", scheme.name, Scheme::ALL.len()),
                    scheme,
                ))
                .child(Label::new(
                    "コンボボックスで配色を切り替えられます。",
                    scheme,
                ))
                .into_any_element(),
            2 => div()
                .flex()
                .flex_col()
                .gap(px(metrics::FIELD_ROW_GAP))
                .child(Label::new(
                    "gpui-98 0.1.0 — GPUI 用 Windows 98 キット",
                    scheme,
                ))
                .child(Label::new(
                    "ベベルは 1px 単位で描画され、ぼかしは一切ありません。",
                    scheme,
                ))
                .into_any_element(),
            _ => {
                let weak2 = weak.clone();
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .child(
                        div().flex_1().child(
                            GroupBox::new("オプション", scheme)
                                .child(
                                    CheckBox::new("classic", "クラシック表示を使う", scheme)
                                        .checked(self.classic)
                                        .on_click(upd(|g| {
                                            g.classic = !g.classic;
                                            g.status = format!(
                                                "クラシック表示: {}",
                                                if g.classic { "オン" } else { "オフ" }
                                            );
                                        })),
                                )
                                .child(
                                    CheckBox::new("anim", "アニメーション", scheme)
                                        .checked(self.animation)
                                        .on_click(upd(|g| {
                                            g.animation = !g.animation;
                                            g.status = format!(
                                                "アニメーション: {}",
                                                if g.animation { "オン" } else { "オフ" }
                                            );
                                        })),
                                )
                                .child(
                                    RadioButton::new("icon-large", "大きいアイコン", scheme)
                                        .selected(self.icon_size == 0)
                                        .on_click(upd(|g| {
                                            g.icon_size = 0;
                                            g.status = "大きいアイコン".to_string();
                                        })),
                                )
                                .child(
                                    RadioButton::new("icon-small", "小さいアイコン", scheme)
                                        .selected(self.icon_size == 1)
                                        .on_click(upd(|g| {
                                            g.icon_size = 1;
                                            g.status = "小さいアイコン".to_string();
                                        })),
                                )
                                .child(
                                    div()
                                        .mt(px(8.0))
                                        .child(TextBox::new(self.input.clone(), scheme)),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .w(px(280.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                ListBox::new("objects", scheme)
                                    .items(vec![
                                        "マイ コンピュータ".to_string(),
                                        "マイドキュメント".to_string(),
                                        "ごみ箱".to_string(),
                                        "ネットワーク".to_string(),
                                    ])
                                    .selected(self.list_selected)
                                    .height(86.0)
                                    .on_select({
                                        let weak = weak2.clone();
                                        move |i, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.list_selected = Some(i);
                                                g.status = format!("{} を選択", i + 1);
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                ComboBox::new("scheme", scheme)
                                    .items(Scheme::ALL.iter().map(|s| s.name.to_string()).collect())
                                    .selected(self.scheme_index)
                                    .width(280.0)
                                    .on_select({
                                        let weak = weak2.clone();
                                        move |i, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.scheme_index = i;
                                                g.scheme = Scheme::ALL[i];
                                                g.status = format!("配色: {}", Scheme::ALL[i].name);
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(ProgressBar::new(scheme).value(self.progress)),
                    )
                    .into_any_element()
            }
        };

        let inner = ClassicWindow::new("gpui-98 — コンポーネント ギャラリー", scheme)
            .active(true) // demo scene: inner window is the active one
            .child(MenuBar::new("menu", scheme).menus(menus).on_select({
                let weak = weak.clone();
                move |id, window, cx| {
                    if id == "exit" {
                        window.remove_window();
                        return;
                    }
                    let _ = weak.update(cx, |g, cx| {
                        g.status = format!("メニュー: {id}");
                        cx.notify();
                    });
                }
            }))
            .child(
                ToolBar::new(scheme)
                    .child(ToolButton::new("tb-new", "新規", scheme).on_click(upd(|g| {
                        g.status = "新規".to_string();
                    })))
                    .child(
                        ToolButton::new("tb-open", "開く", scheme).on_click(upd(|g| {
                            g.status = "開く".to_string();
                        })),
                    )
                    .child(
                        ToolButton::new("tb-save", "保存", scheme).on_click(upd(|g| {
                            g.progress = (g.progress + 0.1).min(1.0);
                            g.status = "保存しました".to_string();
                        })),
                    )
                    .child(
                        ToolButton::new("tb-print", "印刷", scheme)
                            .toggled(self.animation)
                            .on_click(upd(|g| {
                                g.status = "印刷".to_string();
                            })),
                    ),
            )
            .child(
                div()
                    .p(px(10.0))
                    .when(maximized, |d| d.flex_1())
                    .flex()
                    .flex_col()
                    .child(
                        TabControl::new("tabs", scheme)
                            .tabs(vec![
                                "全般".to_string(),
                                "表示".to_string(),
                                "詳細".to_string(),
                            ])
                            .selected(self.tab)
                            .on_select({
                                let weak = weak.clone();
                                move |i, _, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.tab = i;
                                        cx.notify();
                                    });
                                }
                            })
                            .child(div().p(px(5.0)).child(page)),
                    )
                    .child(
                        div()
                            .mt(px(11.0))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(7.0))
                            .child(Button::new("ok", "&OK", scheme).default(true).on_click(upd(
                                |g| {
                                    g.ok_count += 1;
                                    g.status = format!("OK を {} 回押しました", g.ok_count);
                                },
                            )))
                            .child(
                                Button::new("cancel", "キャンセル", scheme).on_click(upd(|g| {
                                    g.status = "キャンセル".to_string();
                                })),
                            )
                            .child(Button::new("apply", "適用", scheme).disabled(true)),
                    ),
            )
            .child(
                div().px(px(3.0)).pb(px(3.0)).child(
                    StatusBar::new(scheme)
                        .panel(self.status.clone(), None)
                        .panel(format!("OK: {} 回", self.ok_count), Some(90.0))
                        .panel("4 個のオブジェクト", Some(130.0)),
                ),
            );

        // Desktop scene + taskbar (shell preview; the shell feature proper
        // comes later).
        let start = Button::new("start", "スタート", scheme)
            .min_width(84.0)
            .on_click(upd(|g| {
                g.status = "スタート メニュー (shell 機能で実装予定)".to_string();
            }));
        div()
            .size_full()
            .bg(scheme.desktop)
            .flex()
            .flex_col()
            .child(if maximized {
                // Maximized: the window fills the desktop above the
                // taskbar, with no frame bevel (ClassicWindow handles
                // the bevel; the scene handles the size).
                div()
                    .flex_1()
                    .flex()
                    .child(div().flex_1().h_full().child(inner))
            } else {
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .pt(px(24.0))
                    .child(div().w(px(680.0)).child(inner))
            })
            .child(
                div()
                    .relative()
                    .h(px(30.0))
                    .bg(scheme.control)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(5.0))
                    .px(px(3.0))
                    .child(start)
                    .child(
                        div()
                            .relative()
                            .w(px(190.0))
                            .h(px(23.0))
                            .bg(scheme.control)
                            .flex()
                            .items_center()
                            .px(px(8.0))
                            .child(Label::new("gpui-98 ギャラリー", scheme).bold(true))
                            .child(bevel_overlay(BevelStyle::RaisedPressed, scheme)),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .relative()
                            .h(px(23.0))
                            .px(px(10.0))
                            .flex()
                            .items_center()
                            .child(Label::new(clock_text(), scheme))
                            .child(bevel_overlay(BevelStyle::Etched, scheme)),
                    )
                    .child(
                        // Taskbar top edge: white line over gray line.
                        gpui_98::kit::canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                window.paint_quad(gpui_98::kit::fill(
                                    Bounds::new(bounds.origin, size(bounds.size.width, px(1.0))),
                                    scheme.control_light_light,
                                ));
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(px(1.0)),
                    ),
            )
            .when(false, |d| d.child(div()))
    }
}

fn main() {
    gpui_98::application().run(|cx| {
        gpui_98::init(cx);
        let bounds = Bounds::new(point(px(80.0), px(60.0)), size(px(760.0), px(470.0)));
        let options = gpui_98::kit::WindowOptions {
            window_bounds: Some(gpui_98::kit::WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui_98::kit::TitlebarOptions {
                title: Some("gpui-98 ギャラリー".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            window_decorations: Some(gpui_98::kit::WindowDecorations::Client),
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        gpui_98::kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| Gallery::new(window, cx))
        })
        .detach();
        let _ = Rc::new(());
    });
}
