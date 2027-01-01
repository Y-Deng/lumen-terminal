use super::*;

fn command(title: &str, op: &'static str, id: &str, confirm: bool) -> El {
    let id = id.to_owned();
    button(title)
        .on_press(move |s: &mut State| s.plugin_manage(vec![op.into(), id.clone()], confirm))
}
fn paste(title: &str, op: &'static str, id: &str) -> El {
    let id = id.to_owned();
    button(title).on_press(move |_: &mut State, tx: &mut Tx| {
        let id = id.clone();
        tx.read_clipboard(move |s: &mut State, c, _| s.plugin_paste(op, &id, c.text()));
    })
}
fn permission(name: &str) -> &str {
    match name {
        "editor.selection" => "读取选区",
        "editor.write" => "写回编辑器",
        "editor.open" => "打开文件",
        "workspace.read" => "读取工程",
        "display" => "富媒体",
        "window.float" => "浮窗",
        "window.split" => "分屏",
        "events" => "事件订阅",
        "network" => "网络",
        "process" => "启动进程",
        other => other,
    }
}
fn lines(mut box_: El, message: &str, color: u32) -> El {
    for line in message.lines().take(24) {
        let mut part = String::new();
        let mut width = 0;
        for token in line.split_inclusive(char::is_whitespace) {
            let size = unicode_width::UnicodeWidthStr::width(token);
            if width > 0 && width + size > 48 {
                box_ = box_.child(label(std::mem::take(&mut part), color, 12.5));
                width = 0;
            }
            for c in token.chars() {
                let n = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                if width + n > 48 {
                    box_ = box_.child(label(std::mem::take(&mut part), color, 12.5));
                    width = 0;
                }
                width += n;
                part.push(c);
            }
        }
        if !part.is_empty() {
            box_ = box_.child(label(part, color, 12.5))
        }
    }
    box_
}
pub(super) fn content(s: &State) -> El {
    let mut view = col().w_full().gap(10.);
    let a = accent(s);
    if s.plugins.busy() {
        return view.child(label("正在读取插件信息…", MID, 13.));
    }
    if let Some(args) = s.plugins.confirm.clone() {
        view = view.child(label("确认操作", TXT, 16.)).child(line());
        view = lines(view, &s.plugins.message, MID);
        return view.child(
            row()
                .gap(8.)
                .child(button("取消").on_press(|s: &mut State| {
                    s.plugins.confirm = None;
                    s.plugins.message.clear()
                }))
                .child(
                    button("确认")
                        .on_press(move |s: &mut State| s.plugin_manage(args.clone(), false)),
                ),
        );
    }
    view = view
        .child(
            row()
                .items_center()
                .gap(6.)
                .child(paste("安装本地插件", "install", ""))
                .child(paste("更新", "update", ""))
                .child(
                    button("诊断")
                        .on_press(|s: &mut State| s.plugin_manage(vec!["doctor".into()], false)),
                )
                .child(spacer())
                .child(button("刷新").on_press(|s: &mut State| s.plugin_manage(vec![], false))),
        )
        .child(label(
            "复制目录路径后安装。GUI 仅解释数据，进程插件拥有当前用户权限。",
            MUTED,
            12.,
        ));
    if !s.plugins.message.is_empty() {
        view = view.child(lines(
            col()
                .w_full()
                .gap(3.)
                .px(10.)
                .py(9.)
                .fill(c(WELL))
                .radius(6.),
            &s.plugins.message,
            a,
        ))
    }
    if s.plugins.rows.is_empty() {
        view = view.child(label("未安装可选插件。Neovim 与原生预览已内置。", MID, 13.))
    }
    for p in &s.plugins.available {
        view = view.child(control(
            &format!("{}   ·   可恢复", p.name),
            command("重新安装", "install", &p.id, false),
        ));
    }
    for (p, last) in &s.plugins.rows {
        let status = if p.error.is_some() {
            ("异常", 0xfaa28d)
        } else if p.enabled {
            ("已启用", a)
        } else {
            ("已停用", MUTED)
        };
        let mut card = col()
            .w_full()
            .gap(8.)
            .px(12.)
            .py(12.)
            .radius(8.)
            .fill(c(WELL))
            .child(
                row()
                    .items_center()
                    .gap(10.)
                    .child(label(p.name.chars().take(18).collect::<String>(), TXT, 15.))
                    .child(label(
                        p.version.chars().take(16).collect::<String>(),
                        MID,
                        12.,
                    ))
                    .child(spacer())
                    .child(label(status.0, status.1, 12.)),
            )
            .child(label(
                format!(
                    "{}   ·   {}   ·   {}",
                    if p.is_gui() {
                        "受限 GUI"
                    } else if p.bundled {
                        "官方组件"
                    } else {
                        "本地进程"
                    },
                    p.command,
                    p.keybinding.as_deref().unwrap_or("无快捷键")
                ),
                MID,
                12.,
            ));
        if let Some(reason) = &p.error {
            card = lines(card, reason, 0xfaa28d);
        }
        if let Some(code) = last.filter(|code| *code != 0) {
            card = card.child(label(format!("上次退出码 {code}"), 0xfaa28d, 12.));
        }
        if !p.permissions.is_empty() {
            card = lines(
                card,
                &format!(
                    "权限  {}",
                    p.permissions
                        .iter()
                        .map(|k| permission(k))
                        .collect::<Vec<_>>()
                        .join(" · ")
                ),
                MUTED,
            )
        }
        if !p.is_gui() {
            for cap in p
                .permissions
                .iter()
                .filter(|v| lumen_plugin_host::plugins::brokered(v))
            {
                let revoked = p.revoked.contains(cap);
                let (op, title) = if revoked {
                    ("grant", "恢复")
                } else {
                    ("revoke", "撤销")
                };
                let id = p.id.clone();
                let key = cap.clone();
                card = card.child(control(
                    &format!(
                        "{}  ·  {}",
                        permission(cap),
                        if revoked { "已撤销" } else { "可用" }
                    ),
                    button(title).on_press(move |s: &mut State| {
                        s.plugin_manage(vec![op.into(), id.clone(), key.clone()], true)
                    }),
                ));
            }
        }
        let deps = p
            .dependencies
            .iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>();
        card = lines(
            card,
            &format!(
                "依赖  {}",
                if deps.is_empty() {
                    "无".into()
                } else {
                    deps.join(", ")
                }
            ),
            MUTED,
        );
        let mut actions = row().gap(5.);
        if p.enabled && p.error.is_none() {
            let p = p.clone();
            actions = actions
                .child(button("运行").on_press(move |s: &mut State| s.launch_plugin(p.clone())));
        }
        let (name, op) = if p.enabled {
            ("停用", "disable")
        } else {
            ("启用", "enable")
        };
        actions = actions.child(command(name, op, &p.id, false));
        if !p.bundled {
            actions = actions.child(command("回滚", "rollback", &p.id, true))
        }
        actions = actions.child(command("卸载", "remove", &p.id, true));
        card = card.child(actions);
        if !p.settings.is_empty() {
            card = lines(
                card,
                &format!(
                    "设置  {}",
                    p.settings
                        .iter()
                        .map(|(k, v)| format!("{k}={}", v.chars().take(64).collect::<String>()))
                        .take(12)
                        .collect::<Vec<_>>()
                        .join("  ")
                ),
                MID,
            )
            .child(paste("应用剪贴板中的 键=值", "config", &p.id));
        }
        view = view.child(card);
    }
    view
}
