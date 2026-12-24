//! gpui-98 gallery: the approved mockup as a real, interactive app.
//!
//! Desktop scene (teal, taskbar) with a classic window inside. The combo
//! box switches color schemes; clicks update the status bar.

use std::rc::Rc;

use gpui_98::kit::base::input::{InputState, TextareaState};
use gpui_98::kit::{
    App, AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement, Render, StatefulInteractiveElement as _, Styled, WeakEntity, Window, div, point,
    prelude::FluentBuilder as _, px, size,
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
    page: usize,
    tri: gpui_98::CheckState,
    multi_selected: Vec<usize>,
    multi_focus: Option<usize>,
    password: Entity<InputState>,
    multiline: Entity<TextareaState>,
    editable: Entity<InputState>,
    mini_tab: usize,
    // Batch B state
    tree_selected: Option<Vec<usize>>,
    listview_mode: usize,
    listview_selected: Option<usize>,
    track: f32,
    spin: i64,
    date: (i32, u32, u32),
    ip: [u8; 4],
    comboex_selected: usize,
    hotkey: String,
    // Batch C state
    expanded: bool,
    toggle_on: bool,
    switch_on: bool,
    carousel: usize,
    grid_selected: Option<usize>,
    color: gpui_98::Rgb,
    split_ratio: f32,
    timer_ticks: usize,
    ac_value: String,
    grid_rows: Vec<Vec<String>>,
    prop_values: Vec<String>,
    // Batch D/E state
    dialog: usize,
    desktop_selected: Option<usize>,
    mdi_active: usize,
    timer_shown: bool,
    inputbox_value: String,
    font_choice: gpui_98::FontChoice,
    folder_selected: String,
    mdi_positions: [(f32, f32); 2],
    band_order: [usize; 2],
}

impl Gallery {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value("C:\\WINDOWS\\Desktop", window, cx);
            state
        });
        let password = cx.new(|cx| {
            let mut state = InputState::new(window, cx).masked(true);
            state.set_value("password98", window, cx);
            state
        });
        let multiline = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx);
            state.set_value("1 行目\n2 行目\n3 行目", window, cx);
            state
        });
        let editable = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value("Classic", window, cx);
            state
        });
        Self {
            page: std::env::var("GPUI98_PAGE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            tri: gpui_98::CheckState::Indeterminate,
            multi_selected: vec![1, 3],
            multi_focus: Some(1),
            password,
            multiline,
            editable,
            mini_tab: 0,
            tree_selected: None,
            listview_mode: 3,
            listview_selected: Some(0),
            track: 0.4,
            spin: 42,
            date: (1998, 6, 25),
            ip: [192, 168, 0, 1],
            comboex_selected: 0,
            hotkey: "Ctrl+Alt+K".to_string(),
            expanded: true,
            toggle_on: true,
            switch_on: true,
            carousel: 0,
            grid_selected: Some(0),
            color: gpui_98::Rgb(0x000080),
            split_ratio: 0.4,
            timer_ticks: 0,
            ac_value: String::new(),
            grid_rows: (0..300)
                .map(|i| {
                    vec![
                        format!("行 {i:03}"),
                        format!("{}", i * 13 % 1000),
                        if i % 2 == 0 {
                            "有効".into()
                        } else {
                            "無効".into()
                        },
                    ]
                })
                .collect(),
            prop_values: (0..60).map(|i| format!("値 {i}")).collect(),
            dialog: 0,
            desktop_selected: Some(0),
            mdi_active: 0,
            timer_shown: true,
            inputbox_value: "新しいフォルダ".to_string(),
            font_choice: gpui_98::FontChoice::default(),
            folder_selected: "C:\\".to_string(),
            mdi_positions: [(8.0, 8.0), (70.0, 44.0)],
            band_order: [0, 1],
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

        let batch_page: Option<gpui_98::kit::AnyElement> = match self.page {
            1 => Some(self.page_a(&weak)),
            2 => Some(self.page_b(&weak)),
            3 => Some(self.page_c(&weak)),
            4 => Some(self.page_d(&weak)),
            5 => Some(self.page_e(&weak)),
            6 => Some(self.page_f(&weak)),
            7 => Some(self.page_b2(&weak)),
            _ => None,
        };
        let inner =
            ClassicWindow::new("gpui-98 — コンポーネント ギャラリー", scheme)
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
                        .child(div().flex().flex_row().gap(px(4.0)).pb(px(6.0)).children(
                            (0..8).map(|i| {
                                let weak = weak.clone();
                                let label = [
                                    "全般",
                                    "A コア",
                                    "B comctl",
                                    "C 拡張",
                                    "D ダイアログ",
                                    "E シェル",
                                    "F 配色",
                                    "B2 日付",
                                ][i];
                                Button::new(format!("page-{i}"), label, scheme)
                                    .min_width(64.0)
                                    .default(self.page == i)
                                    .on_click(move |_, cx| {
                                        let _ = weak.update(cx, |g, cx| {
                                            g.page = i;
                                            cx.notify();
                                        });
                                    })
                                    .into_any_element()
                            }),
                        ))
                        .when_some(batch_page, |d, page| d.child(page))
                        .when(self.page == 0, |d| {
                            d.child(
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
                        })
                        .child(
                            div()
                                .mt(px(11.0))
                                .flex()
                                .flex_row()
                                .justify_end()
                                .gap(px(7.0))
                                .child(Button::new("ok", "&OK", scheme).default(true).on_click(
                                    upd(|g| {
                                        g.ok_count += 1;
                                        g.status = format!("OK を {} 回押しました", g.ok_count);
                                    }),
                                ))
                                .child(Button::new("cancel", "キャンセル", scheme).on_click(upd(
                                    |g| {
                                        g.status = "キャンセル".to_string();
                                    },
                                )))
                                .child(Button::new("apply", "適用", scheme).disabled(true)),
                        ),
                )
                .child(
                    div().px(px(3.0)).pb(px(3.0)).child(
                        StatusBar::new(scheme)
                            .size_grip(true)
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

impl Gallery {
    fn page_a(&self, weak: &WeakEntity<Self>) -> gpui_98::kit::AnyElement {
        let scheme = self.scheme;
        let items: Vec<String> = (0..300).map(|i| format!("項目 {i:03}")).collect();
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                CheckBox::new("tri", "3 状態チェック", scheme)
                                    .state(self.tri)
                                    .on_click({
                                        let weak = weak.clone();
                                        move |_, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.tri = g.tri.next(true);
                                                g.status = format!("チェック: {:?}", g.tri);
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(Label::new("パスワード:", scheme))
                            .child(TextBox::password(self.password.clone(), scheme))
                            .child(Label::new("複数行:", scheme))
                            .child(TextBox::multiline(self.multiline.clone(), scheme).height(44.0))
                            .child(
                                EditableComboBox::new("edit-combo", self.editable.clone(), scheme)
                                    .items(Scheme::ALL.iter().map(|s| s.name.to_string()).collect())
                                    .width(220.0)
                                    .on_select({
                                        let weak = weak.clone();
                                        move |i, window, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.editable.update(cx, |st, cx| {
                                                    st.set_value(Scheme::ALL[i].name, window, cx)
                                                });
                                                g.status =
                                                    format!("編集コンボ: {}", Scheme::ALL[i].name);
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                ContextMenu::new("ctx", scheme)
                                    .items(vec![
                                        MenuItem::new("open", "開く(&O)"),
                                        MenuItem::new("edit", "編集(&E)"),
                                        MenuItem::separator(),
                                        MenuItem::new("del", "削除(&D)"),
                                    ])
                                    .on_select({
                                        let weak = weak.clone();
                                        move |id, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.status = format!("コンテキスト: {id}");
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .child(
                                        div()
                                            .relative()
                                            .h(px(28.0))
                                            .bg(scheme.window)
                                            .flex()
                                            .items_center()
                                            .px(px(6.0))
                                            .child(Label::new(
                                                "右クリックでコンテキスト メニュー",
                                                scheme,
                                            ))
                                            .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w(px(250.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(Label::new("複数選択 (300 項目, Ctrl/Shift):", scheme))
                            .child(
                                ListBox::new("multi", scheme)
                                    .items(items)
                                    .multi(true)
                                    .selected(self.multi_focus)
                                    .selected_set(self.multi_selected.clone())
                                    .height(80.0)
                                    .on_select({
                                        let weak = weak.clone();
                                        move |i, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.multi_focus = Some(i);
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .on_select_multi({
                                        let weak = weak.clone();
                                        move |set, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.status = format!("{} 項目選択", set.len());
                                                g.multi_selected = set;
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.0))
                                    .child(
                                        PictureBox::new(scheme)
                                            .icon(gpui_98::IconKind::Computer)
                                            .size(48.0, 48.0),
                                    )
                                    .child(
                                        PictureBox::new(scheme)
                                            .icon(gpui_98::IconKind::FolderOpen)
                                            .size(48.0, 48.0),
                                    )
                                    .child(
                                        PictureBox::new(scheme)
                                            .icon(gpui_98::IconKind::Trash)
                                            .size(48.0, 48.0),
                                    )
                                    .child(ToolTip::new("tip", "ツールチップです", scheme).child(
                                        Button::new("tip-btn", "ヒント", scheme).min_width(64.0),
                                    )),
                            )
                            .child(ProgressBar::new(scheme).value(self.progress).smooth(true)),
                    ),
            )
            .child(
                ToolBar::new(scheme)
                    .child(
                        ToolButton::new("tb2-new", "新規", scheme)
                            .icon(gpui_98::IconKind::Document)
                            .layout(gpui_98::ToolTextLayout::Below),
                    )
                    .child(
                        ToolButton::new("tb2-open", "開く", scheme)
                            .icon(gpui_98::IconKind::FolderOpen)
                            .layout(gpui_98::ToolTextLayout::Below),
                    )
                    .child(
                        ToolButton::new("tb2-save", "保存", scheme)
                            .icon(gpui_98::IconKind::Disk)
                            .layout(gpui_98::ToolTextLayout::Below)
                            .disabled(true),
                    )
                    .child(
                        ToolButton::new("tb2-print", "印刷", scheme)
                            .icon(gpui_98::IconKind::Printer)
                            .layout(gpui_98::ToolTextLayout::Right),
                    )
                    .child(
                        ToolButton::new("tb2-help", "", scheme)
                            .icon(gpui_98::IconKind::Help)
                            .layout(gpui_98::ToolTextLayout::None),
                    ),
            )
            .child(
                TabControl::new("mini-tabs", scheme)
                    .tabs((0..8).map(|i| format!("タブ{}", i + 1)).collect())
                    .tabs_per_row(4)
                    .selected(self.mini_tab)
                    .on_select({
                        let weak = weak.clone();
                        move |i, _, cx| {
                            let _ = weak.update(cx, |g, cx| {
                                g.mini_tab = i;
                                cx.notify();
                            });
                        }
                    })
                    .child(Label::new(
                        format!("複数行タブ: {} 番目", self.mini_tab + 1),
                        scheme,
                    )),
            )
            .into_any_element()
    }
    fn page_b(&self, weak: &WeakEntity<Self>) -> gpui_98::kit::AnyElement {
        let scheme = self.scheme;
        let nodes: Vec<TreeNode> = (0..10)
            .map(|f| {
                let mut node =
                    TreeNode::new(format!("フォルダ {f}")).icon(gpui_98::IconKind::Folder);
                for i in 0..30 {
                    node = node.child(
                        TreeNode::new(format!("ファイル {f}-{i:02}.txt"))
                            .icon(gpui_98::IconKind::Document),
                    );
                }
                node
            })
            .collect();
        let items: Vec<ListViewItem> = (0..300)
            .map(|i| {
                ListViewItem::new(format!("項目 {i:03}"))
                    .icon(if i % 3 == 0 {
                        gpui_98::IconKind::Folder
                    } else {
                        gpui_98::IconKind::Document
                    })
                    .column(format!("{} KB", i * 7 % 900 + 1))
                    .column("テキスト ドキュメント".to_string())
            })
            .collect();
        let modes = [
            ListViewMode::Icon,
            ListViewMode::SmallIcon,
            ListViewMode::List,
            ListViewMode::Details,
        ];
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child({
                // Bands reorder when a gripper drag crosses a band.
                let make_band = |which: usize| {
                    let drop_weak = weak.clone();
                    let on_drop =
                        move |dy: f32, _: &mut gpui_98::kit::Window, cx: &mut gpui_98::kit::App| {
                            let _ = drop_weak.update(cx, |g, cx| {
                                if dy.abs() > 14.0 {
                                    g.band_order.swap(0, 1);
                                    g.status = "バンドを並べ替えました".into();
                                }
                                cx.notify();
                            });
                        };
                    if which == 0 {
                        RebarBand::new("band1", scheme)
                            .on_drop(on_drop)
                            .child(Label::new("アドレス:", scheme))
                            .child(
                                ComboBoxEx::new("comboex", scheme)
                                    .items(vec![
                                        (
                                            "マイ コンピュータ".to_string(),
                                            gpui_98::IconKind::Computer,
                                        ),
                                        ("C:\\".to_string(), gpui_98::IconKind::Drive),
                                        ("マイドキュメント".to_string(), gpui_98::IconKind::Folder),
                                    ])
                                    .selected(self.comboex_selected)
                                    .on_select({
                                        let weak = weak.clone();
                                        move |i, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.comboex_selected = i;
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .into_any_element()
                    } else {
                        RebarBand::new("band2", scheme)
                            .on_drop(on_drop)
                            .child(Label::new("リンク", scheme))
                            .into_any_element()
                    }
                };
                Rebar::new(scheme)
                    .child(make_band(self.band_order[0]))
                    .child(make_band(self.band_order[1]))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(220.0))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(Label::new("ツリー (310 ノード):", scheme))
                            .child(
                                TreeView::new("tree", scheme)
                                    .nodes(nodes)
                                    .selected(self.tree_selected.clone())
                                    .height(150.0)
                                    .on_select({
                                        let weak = weak.clone();
                                        move |path, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.status = format!("ツリー: {path:?}");
                                                g.tree_selected = Some(path);
                                                cx.notify();
                                            });
                                        }
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(4.0))
                                    .children((0..4).map(|i| {
                                        let weak = weak.clone();
                                        Button::new(
                                            format!("lv-mode-{i}"),
                                            ["アイコン", "小さいアイコン", "一覧", "詳細"][i],
                                            scheme,
                                        )
                                        .min_width(76.0)
                                        .default(self.listview_mode == i)
                                        .on_click(move |_, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.listview_mode = i;
                                                cx.notify();
                                            });
                                        })
                                        .into_any_element()
                                    })),
                            )
                            .child(
                                ListView::new("listview", scheme)
                                    .items(items)
                                    .mode(modes[self.listview_mode])
                                    .selected(self.listview_selected)
                                    .columns(vec![
                                        ("名前".to_string(), 150.0),
                                        ("サイズ".to_string(), 70.0),
                                        ("種類".to_string(), 150.0),
                                    ])
                                    .height(150.0)
                                    .on_select({
                                        let weak = weak.clone();
                                        move |i, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.listview_selected = Some(i);
                                                g.status = format!("リスト: 項目 {i:03}");
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .on_sort({
                                        let weak = weak.clone();
                                        move |c, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.status = format!("列 {c} で並べ替え");
                                                cx.notify();
                                            });
                                        }
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    .items_center()
                    .child(
                        div().w(px(220.0)).child(
                            TrackBar::new("track", scheme)
                                .value(self.track)
                                .ticks(11)
                                .on_change({
                                    let weak = weak.clone();
                                    move |v, _, cx| {
                                        let _ = weak.update(cx, |g, cx| {
                                            g.track = v;
                                            g.status = format!("トラック: {:.0}%", v * 100.0);
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                    )
                    .child(
                        UpDown::new("spin", scheme)
                            .value(self.spin)
                            .range(0, 999)
                            .on_change({
                                let weak = weak.clone();
                                move |v, _, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.spin = v;
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        HotKey::new("hotkey", scheme)
                            .value(self.hotkey.clone())
                            .on_change({
                                let weak = weak.clone();
                                move |v, _, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.hotkey = v;
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(IPAddress::new("ip", scheme).value(self.ip).on_change({
                        let weak = weak.clone();
                        move |v, _, cx| {
                            let _ = weak.update(cx, |g, cx| {
                                g.ip = v;
                                cx.notify();
                            });
                        }
                    })),
            )
            .into_any_element()
    }
    fn page_b2(&self, weak: &WeakEntity<Self>) -> gpui_98::kit::AnyElement {
        let scheme = self.scheme;
        div()
            .flex()
            .flex_row()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(Label::new("カレンダー:", scheme))
                    .child(MonthCal::new("cal", scheme).date(self.date).on_select({
                        let weak = weak.clone();
                        move |d, _, cx| {
                            let _ = weak.update(cx, |g, cx| {
                                g.date = d;
                                g.status = format!("日付: {}-{:02}-{:02}", d.0, d.1, d.2);
                                cx.notify();
                            });
                        }
                    }))
                    .child(
                        DateTimePicker::new("dtp", scheme)
                            .date(self.date)
                            .on_change({
                                let weak = weak.clone();
                                move |d, _, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.date = d;
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(Label::new("アニメーション (クリックで再生/停止):", scheme))
                    .child(Animation::new("anim", scheme))
                    .child(Label::new("ページャ:", scheme))
                    .child(
                        Pager::new("pager", scheme).child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(4.0))
                                .children((0..20).map(|i| {
                                    Button::new(
                                        format!("pager-btn-{i}"),
                                        format!("ボタン{}", i + 1),
                                        scheme,
                                    )
                                    .min_width(84.0)
                                    .into_any_element()
                                })),
                        ),
                    )
                    .child(
                        HeaderControl::new("header", scheme)
                            .columns(vec![
                                ("名前".to_string(), 160.0),
                                ("サイズ".to_string(), 80.0),
                                ("更新日時".to_string(), 140.0),
                            ])
                            .on_sort({
                                let weak = weak.clone();
                                move |c, _, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.status = format!("ヘッダー列 {c}");
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            )
            .into_any_element()
    }
    fn page_c(&self, weak: &WeakEntity<Self>) -> gpui_98::kit::AnyElement {
        let scheme = self.scheme;
        let menu_items = || {
            vec![
                MenuItem::new("a", "項目 A"),
                MenuItem::new("b", "項目 B"),
                MenuItem::separator(),
                MenuItem::new("c", "項目 C"),
            ]
        };
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .items_start()
                    .child(
                        SplitButton::new("split-btn", "保存", scheme)
                            .items(menu_items())
                            .on_click({
                                let weak = weak.clone();
                                move |_, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.status = "分割ボタン: 保存".into();
                                        cx.notify();
                                    });
                                }
                            })
                            .on_menu({
                                let weak = weak.clone();
                                move |id, _, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.status = format!("分割ボタン: {id}");
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        DropDownButton::new("dd-btn", "表示", scheme)
                            .items(menu_items())
                            .on_menu({
                                let weak = weak.clone();
                                move |id, _, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.status = format!("ドロップダウン: {id}");
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        ToggleButton::new("toggle-btn", "太字", scheme)
                            .toggled(self.toggle_on)
                            .on_click({
                                let weak = weak.clone();
                                move |_, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.toggle_on = !g.toggle_on;
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        ToggleSwitch::new("switch", "有効", scheme)
                            .on(self.switch_on)
                            .on_click({
                                let weak = weak.clone();
                                move |_, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.switch_on = !g.switch_on;
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        ColorPicker::new("colorpicker", scheme)
                            .value(self.color)
                            .on_change({
                                let weak = weak.clone();
                                move |c, _, cx| {
                                    let _ = weak.update(cx, |g, cx| {
                                        g.color = c;
                                        g.status = format!("色: #{:06x}", c.0);
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(Label::new(
                                format!("タイマー: {} 回", self.timer_ticks),
                                scheme,
                            ))
                            .child(
                                Button::new(
                                    "timer-toggle",
                                    if self.timer_shown {
                                        "タイマーを外す"
                                    } else {
                                        "タイマーを付ける"
                                    },
                                    scheme,
                                )
                                .min_width(110.0)
                                .on_click({
                                    let weak = weak.clone();
                                    move |_, cx| {
                                        let _ = weak.update(cx, |g, cx| {
                                            g.timer_shown = !g.timer_shown;
                                            cx.notify();
                                        });
                                    }
                                }),
                            )
                            .when(self.timer_shown, |d| {
                                d.child(
                                    Timer::new("gallery-timer")
                                        .interval_ms(1000)
                                        .running(true)
                                        .on_tick({
                                            let weak = weak.clone();
                                            move |_, cx| {
                                                let _ = weak.update(cx, |g, cx| {
                                                    g.timer_ticks += 1;
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .items_start()
                    .child(
                        div()
                            .w(px(300.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                Expander::new("expander", "詳細設定", scheme)
                                    .expanded(self.expanded)
                                    .on_toggle({
                                        let weak = weak.clone();
                                        move |v, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.expanded = v;
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .child(
                                        CheckBox::new(
                                            "exp-check",
                                            "高度なオプションを表示",
                                            scheme,
                                        )
                                        .checked(true),
                                    ),
                            )
                            .child(
                                AutoCompleteBox::new("ac", scheme)
                                    .items((0..300).map(|i| format!("候補 {i:03}")).collect())
                                    .value(self.ac_value.clone())
                                    .placeholder("候補を入力")
                                    .width(240.0)
                                    .on_change({
                                        let weak = weak.clone();
                                        move |v, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.ac_value = v;
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .on_select({
                                        let weak = weak.clone();
                                        move |v, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.ac_value = v.clone();
                                                g.status = format!("候補: {v}");
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                Carousel::new("carousel", scheme)
                                    .slides(vec![
                                        "スライド 1".into(),
                                        "スライド 2".into(),
                                        "スライド 3".into(),
                                        "スライド 4".into(),
                                    ])
                                    .selected(self.carousel)
                                    .width(280.0)
                                    .height(54.0)
                                    .on_select({
                                        let weak = weak.clone();
                                        move |i, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.carousel = i;
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.0))
                                    .child(
                                        Shape::new(gpui_98::ShapeKind::Rectangle, scheme)
                                            .size(36.0, 28.0),
                                    )
                                    .child(
                                        Shape::new(gpui_98::ShapeKind::Circle, scheme)
                                            .size(28.0, 28.0),
                                    )
                                    .child(
                                        Shape::new(gpui_98::ShapeKind::Triangle, scheme)
                                            .size(32.0, 28.0),
                                    )
                                    .child(
                                        Shape::new(gpui_98::ShapeKind::Line, scheme)
                                            .size(40.0, 28.0),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                SplitView::new("splitview", scheme)
                                    .ratio(self.split_ratio)
                                    .first(
                                        div()
                                            .relative()
                                            .h(px(50.0))
                                            .bg(scheme.window)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(Label::new("左ペイン", scheme))
                                            .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                                    )
                                    .second(
                                        div()
                                            .relative()
                                            .h(px(50.0))
                                            .bg(scheme.window)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(Label::new("右ペイン", scheme))
                                            .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                                    )
                                    .on_ratio({
                                        let weak = weak.clone();
                                        move |r, _, cx| {
                                            let _ = weak.update(cx, |g, cx| {
                                                g.split_ratio = r;
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                DockPanel::new("dock", scheme)
                                    .titles(vec!["出力".into(), "エラー一覧".into()])
                                    .child(
                                        DockPane::new("dock1", "出力", scheme)
                                            .child(Label::new("ビルドが完了しました。", scheme)),
                                    )
                                    .child(
                                        DockPane::new("dock2", "エラー一覧", scheme)
                                            .child(Label::new("エラーはありません。", scheme)),
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(
                        div().flex_1().child(
                            DataGrid::new("datagrid", scheme)
                                .columns(vec![
                                    ("名前".to_string(), 120.0),
                                    ("値".to_string(), 70.0),
                                    ("状態".to_string(), 80.0),
                                ])
                                .rows(self.grid_rows.clone())
                                .selected(self.grid_selected)
                                .height(86.0)
                                .on_select({
                                    let weak = weak.clone();
                                    move |i, _, cx| {
                                        let _ = weak.update(cx, |g, cx| {
                                            g.grid_selected = Some(i);
                                            cx.notify();
                                        });
                                    }
                                })
                                .on_edit({
                                    let weak = weak.clone();
                                    move |row, col, value, _, cx| {
                                        let _ = weak.update(cx, |g, cx| {
                                            if let Some(c) = g
                                                .grid_rows
                                                .get_mut(row)
                                                .and_then(|r| r.get_mut(col))
                                            {
                                                *c = value;
                                            }
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                    )
                    .child(
                        div().w(px(300.0)).child(
                            PropertyGrid::new("props", scheme)
                                .rows(
                                    (0..60)
                                        .map(|i| {
                                            (
                                                format!("プロパティ {i}"),
                                                self.prop_values[i].clone(),
                                                i % 3 != 0,
                                            )
                                        })
                                        .collect(),
                                )
                                .height(86.0)
                                .on_edit({
                                    let weak = weak.clone();
                                    move |i, v, _, cx| {
                                        let _ = weak.update(cx, |g, cx| {
                                            g.prop_values[i] = v.clone();
                                            g.status = format!("プロパティ {i} = {v}");
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                    ),
            )
            .into_any_element()
    }
    fn page_d(&self, weak: &WeakEntity<Self>) -> gpui_98::kit::AnyElement {
        let scheme = self.scheme;
        let names = [
            "入力",
            "バージョン",
            "フォント",
            "色",
            "開く",
            "保存",
            "検索/置換",
            "印刷",
            "ページ設定",
            "フォルダ",
        ];
        let close = {
            let weak = weak.clone();
            move |_: &mut gpui_98::kit::Window, cx: &mut gpui_98::kit::App| {
                let _ = weak.update(cx, |g, cx| {
                    g.status = "ダイアログを閉じました".into();
                    cx.notify();
                });
            }
        };
        let dialog: gpui_98::kit::AnyElement = match self.dialog {
            0 => InputBox::new(
                "inputbox",
                "名前の入力",
                "新しい名前を入力してください:",
                scheme,
            )
            .value(self.inputbox_value.clone())
            .on_change({
                let weak = weak.clone();
                move |v, _, cx| {
                    let _ = weak.update(cx, |g, cx| {
                        g.inputbox_value = v;
                        cx.notify();
                    });
                }
            })
            .on_ok({
                let weak = weak.clone();
                move |v, _, cx| {
                    let _ = weak.update(cx, |g, cx| {
                        g.status = format!("入力: {v}");
                        cx.notify();
                    });
                }
            })
            .on_cancel(close.clone())
            .into_any_element(),
            1 => AboutDialog::new(
                "about",
                "gpui-98 ギャラリー",
                "バージョン 0.1.0",
                "Copyright (C) 2026 Samek86",
                scheme,
            )
            .on_ok(close.clone())
            .into_any_element(),
            2 => FontDialog::new("fontdlg", scheme)
                .value(self.font_choice.clone())
                .on_change({
                    let weak = weak.clone();
                    move |f, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.font_choice = f;
                            cx.notify();
                        });
                    }
                })
                .on_ok({
                    let weak = weak.clone();
                    move |f, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.status = format!("フォント: {} {}pt", f.family, f.size);
                            cx.notify();
                        });
                    }
                })
                .on_cancel(close.clone())
                .into_any_element(),
            3 => ColorDialog::new("colordlg", scheme)
                .value(self.color)
                .on_ok({
                    let weak = weak.clone();
                    move |c, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.color = c;
                            g.status = format!("色: #{:06x}", c.0);
                            cx.notify();
                        });
                    }
                })
                .on_cancel(close.clone())
                .into_any_element(),
            4 | 5 => FileDialog::new("filedlg", scheme)
                .mode(if self.dialog == 4 {
                    FileDialogMode::Open
                } else {
                    FileDialogMode::Save
                })
                .directory("C:\\My Documents")
                .files(
                    (0..40)
                        .map(|i| (format!("文書 {i:02}.txt"), "1 KB".to_string(), false))
                        .chain((0..5).map(|i| (format!("フォルダ {i}"), String::new(), true)))
                        .collect(),
                )
                .file_types(vec![
                    "テキスト文書 (*.txt)".into(),
                    "すべてのファイル (*.*)".into(),
                ])
                .on_ok({
                    let weak = weak.clone();
                    move |path, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.status = format!("ファイル: {path}");
                            cx.notify();
                        });
                    }
                })
                .on_navigate({
                    let weak = weak.clone();
                    move |dir, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.status = format!("移動: {dir}");
                            cx.notify();
                        });
                    }
                })
                .on_cancel(close.clone())
                .into_any_element(),
            6 => FindReplaceDialog::new("finddlg", scheme)
                .replace(true)
                .on_find({
                    let weak = weak.clone();
                    move |v, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.status = format!("検索: {v}");
                            cx.notify();
                        });
                    }
                })
                .on_replace({
                    let weak = weak.clone();
                    move |a, b, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.status = format!("置換: {a} -> {b}");
                            cx.notify();
                        });
                    }
                })
                .on_close(close.clone())
                .into_any_element(),
            7 => PrintDialog::new("printdlg", scheme)
                .printers(vec!["Canon LBP-2000".into(), "EPSON PM-800".into()])
                .on_ok({
                    let weak = weak.clone();
                    move |c, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.status = format!("印刷: {} x{}", c.printer, c.copies);
                            cx.notify();
                        });
                    }
                })
                .on_cancel(close.clone())
                .into_any_element(),
            8 => PageSetupDialog::new("pagesetup", scheme)
                .on_ok({
                    let weak = weak.clone();
                    move |c, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.status = format!("用紙: {}", c.paper);
                            cx.notify();
                        });
                    }
                })
                .on_cancel(close.clone())
                .into_any_element(),
            _ => FolderBrowserDialog::new("folderdlg", scheme)
                .folders(vec![
                    FolderNode::new("デスクトップ", "C:\\Windows\\デスクトップ")
                        .icon(gpui_98::IconKind::Computer)
                        .children(vec![
                            FolderNode::new("マイ ドキュメント", "C:\\My Documents")
                                .icon(gpui_98::IconKind::Folder),
                        ]),
                    FolderNode::new("マイ コンピュータ", "C:\\")
                        .icon(gpui_98::IconKind::Computer)
                        .children(vec![
                            FolderNode::new("(C:)", "C:\\").icon(gpui_98::IconKind::Drive),
                            FolderNode::new("(D:)", "D:\\").icon(gpui_98::IconKind::Cd),
                        ]),
                ])
                .selected(self.folder_selected.clone())
                .on_select({
                    let weak = weak.clone();
                    move |path, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.folder_selected = path;
                            cx.notify();
                        });
                    }
                })
                .on_ok({
                    let weak = weak.clone();
                    move |path, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.status = format!("フォルダ: {path}");
                            cx.notify();
                        });
                    }
                })
                .on_cancel(close.clone())
                .into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(4.0))
                    .children((0..names.len()).map(|i| {
                        let weak = weak.clone();
                        Button::new(format!("dlg-{i}"), names[i], scheme)
                            .min_width(72.0)
                            .default(self.dialog == i)
                            .on_click(move |_, cx| {
                                let _ = weak.update(cx, |g, cx| {
                                    g.dialog = i;
                                    cx.notify();
                                });
                            })
                            .into_any_element()
                    })),
            )
            .child(div().flex().justify_center().child(dialog))
            .into_any_element()
    }
    fn page_e(&self, weak: &WeakEntity<Self>) -> gpui_98::kit::AnyElement {
        let scheme = self.scheme;
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(
                        div().flex_1().child(
                            Desktop::new("desktop", scheme)
                                .icons(vec![
                                    DesktopIcon::new(
                                        "マイ コンピュータ",
                                        gpui_98::IconKind::Computer,
                                    ),
                                    DesktopIcon::new("ごみ箱", gpui_98::IconKind::Trash),
                                    DesktopIcon::new(
                                        "マイ ドキュメント",
                                        gpui_98::IconKind::Folder,
                                    ),
                                    DesktopIcon::new("ネットワーク", gpui_98::IconKind::Network),
                                ])
                                .selected(self.desktop_selected)
                                .on_select({
                                    let weak = weak.clone();
                                    move |i, _, cx| {
                                        let _ = weak.update(cx, |g, cx| {
                                            g.desktop_selected = Some(i);
                                            cx.notify();
                                        });
                                    }
                                })
                                .on_open({
                                    let weak = weak.clone();
                                    move |i, _, cx| {
                                        let _ = weak.update(cx, |g, cx| {
                                            g.status = format!("デスクトップ アイコン {i} を開く");
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                    )
                    .child(
                        div().w(px(300.0)).h(px(168.0)).flex().child(
                            MdiClient::new("mdi", scheme)
                                .child(
                                    MdiChild::new("mdi1", "文書1 - メモ帳", scheme)
                                        .position(self.mdi_positions[0].0, self.mdi_positions[0].1)
                                        .on_position_change({
                                            let weak = weak.clone();
                                            move |x, y, _, cx| {
                                                let _ = weak.update(cx, |g, cx| {
                                                    g.mdi_positions[0] = (x, y);
                                                    cx.notify();
                                                });
                                            }
                                        })
                                        .size(220.0, 110.0)
                                        .active(self.mdi_active == 0)
                                        .on_activate({
                                            let weak = weak.clone();
                                            move |_, cx| {
                                                let _ = weak.update(cx, |g, cx| {
                                                    g.mdi_active = 0;
                                                    cx.notify();
                                                });
                                            }
                                        })
                                        .child(Label::new("MDI 子ウィンドウ 1", scheme)),
                                )
                                .child(
                                    MdiChild::new("mdi2", "文書2 - メモ帳", scheme)
                                        .position(self.mdi_positions[1].0, self.mdi_positions[1].1)
                                        .on_position_change({
                                            let weak = weak.clone();
                                            move |x, y, _, cx| {
                                                let _ = weak.update(cx, |g, cx| {
                                                    g.mdi_positions[1] = (x, y);
                                                    cx.notify();
                                                });
                                            }
                                        })
                                        .size(220.0, 110.0)
                                        .active(self.mdi_active == 1)
                                        .on_activate({
                                            let weak = weak.clone();
                                            move |_, cx| {
                                                let _ = weak.update(cx, |g, cx| {
                                                    g.mdi_active = 1;
                                                    cx.notify();
                                                });
                                            }
                                        })
                                        .child(Label::new(
                                            "MDI 子ウィンドウ 2 (ドラッグ可)",
                                            scheme,
                                        )),
                                ),
                        ),
                    ),
            )
            .child(
                Taskbar::new("taskbar", scheme)
                    .tasks(vec![
                        TaskItem::new("gpui-98 ギャラリー").icon(gpui_98::IconKind::Computer),
                        TaskItem::new("メモ帳").icon(gpui_98::IconKind::Document),
                    ])
                    .active_task(Some(0))
                    .clock("午後 3:24")
                    .tray_icons(vec![gpui_98::IconKind::Music, gpui_98::IconKind::Network])
                    .start_banner("Windows 98")
                    .start_menu(vec![
                        StartMenuItem::new("programs", "プログラム", gpui_98::IconKind::Folder),
                        StartMenuItem::new(
                            "documents",
                            "最近使ったファイル",
                            gpui_98::IconKind::Document,
                        ),
                        StartMenuItem::new("settings", "設定", gpui_98::IconKind::Settings),
                        StartMenuItem::new("find", "検索", gpui_98::IconKind::Search),
                        StartMenuItem::new("help", "ヘルプ", gpui_98::IconKind::Help),
                        StartMenuItem::new(
                            "run",
                            "ファイル名を指定して実行",
                            gpui_98::IconKind::Play,
                        ),
                        StartMenuItem::separator(),
                        StartMenuItem::new("shutdown", "Windows の終了", gpui_98::IconKind::Stop),
                    ])
                    .on_start_select({
                        let weak = weak.clone();
                        move |id, _, cx| {
                            let _ = weak.update(cx, |g, cx| {
                                g.status = format!("スタート: {id}");
                                cx.notify();
                            });
                        }
                    })
                    .on_task({
                        let weak = weak.clone();
                        move |i, _, cx| {
                            let _ = weak.update(cx, |g, cx| {
                                g.status = format!("タスク {i}");
                                cx.notify();
                            });
                        }
                    }),
            )
            .into_any_element()
    }
    fn page_f(&self, weak: &WeakEntity<Self>) -> gpui_98::kit::AnyElement {
        // All 14 schemes as mini windows; click applies the scheme.
        let cards: Vec<gpui_98::kit::AnyElement> = Scheme::ALL
            .iter()
            .enumerate()
            .map(|(i, sc)| {
                let sc = *sc;
                let weak = weak.clone();
                div()
                    .id(format!("scheme-{i}"))
                    .relative()
                    .w(px(148.0))
                    .bg(sc.control)
                    .flex()
                    .flex_col()
                    .on_click(move |_, _, cx| {
                        let _ = weak.update(cx, |g, cx| {
                            g.scheme_index = i;
                            g.scheme = Scheme::ALL[i];
                            g.status = format!("配色: {}", Scheme::ALL[i].name);
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .h(px(18.0))
                            .px(px(4.0))
                            .flex()
                            .items_center()
                            .bg(gpui_98::kit::linear_gradient(
                                90.0,
                                gpui_98::kit::linear_color_stop(sc.active_caption, 0.0),
                                gpui_98::kit::linear_color_stop(sc.gradient_active_caption, 1.0),
                            ))
                            .child(
                                Label::new(sc.name, sc)
                                    .color(sc.active_caption_text)
                                    .bold(true),
                            ),
                    )
                    .child(
                        div()
                            .p(px(5.0))
                            .flex()
                            .flex_row()
                            .gap(px(5.0))
                            .items_center()
                            .child(Button::new(format!("scheme-btn-{i}"), "OK", sc).min_width(52.0))
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .h(px(18.0))
                                    .bg(sc.window)
                                    .flex()
                                    .items_center()
                                    .px(px(3.0))
                                    .child(Label::new("Aa あ", sc).color(sc.window_text))
                                    .child(bevel_overlay(BevelStyle::Sunken, sc)),
                            )
                            .child(div().w(px(18.0)).h(px(18.0)).bg(sc.highlight)),
                    )
                    .child(bevel_overlay(BevelStyle::Raised, sc))
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(8.0))
            .children(cards)
            .into_any_element()
    }
}

fn main() {
    gpui_98::application().run(|cx| {
        gpui_98::init(cx);
        // Default is grayscale over the classic font stack. The 1-bit
        // aliased texture is an explicit opt-in: build with
        // --features aliased-text and set GPUI98_ALIASED=1.
        if std::env::var_os("GPUI98_ALIASED").is_some() {
            #[cfg(feature = "aliased-text")]
            cx.set_text_rendering_mode(gpui_98::kit::TextRenderingMode::Aliased);
            #[cfg(not(feature = "aliased-text"))]
            eprintln!(
                "GPUI98_ALIASED set but built without --features aliased-text; staying grayscale"
            );
        }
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
