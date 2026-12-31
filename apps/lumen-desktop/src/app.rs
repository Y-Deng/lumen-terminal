#[path = "objects.rs"]
pub(crate) mod objects;
#[path = "wake.rs"]
mod wake;
use crate::{
    backend::{Output, Session},
    chrome,
    core::Core,
    input,
    layout::{Axis, Id, Rect, Snapshot, Workspace, MAX_PANES, MAX_WORKSPACES},
    widget::TerminalView,
};
use alacritty_terminal::{
    grid::Scroll,
    index::{Column, Line, Point as TermPoint, Side},
    selection::{Selection, SelectionType},
    term::TermMode,
};
use iced::{
    keyboard::{self, key::Named, Key},
    widget::{
        button, column, container, mouse_area, opaque, pick_list, pin, responsive, row, scrollable,
        stack, text, Space,
    },
    Color, Element, Event, Length, Point, Size, Subscription, Task,
};
use lumen_protocol::EditorNavigation;
use std::{collections::BTreeMap, path::PathBuf, time::Duration};

pub struct Pane {
    pub session: Option<Session<lumen_core::graphics::Batch>>,
    pub core: Core,
    pub error: Option<String>,
}

struct EditorReturn {
    origin: Id,
    ticket: String,
    origin_zoom: Option<Id>,
    origin_floats: bool,
    destination_floats: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(app: &mut App, character: &str, modifiers: keyboard::Modifiers) {
        let _ = app.key(keyboard::Event::KeyPressed {
            key: Key::Character(character.into()),
            modified_key: Key::Character(character.into()),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        });
    }
    #[test]
    fn alt_f_toggles_floats_in_application_and_passthrough_modes_without_losing_panes() {
        for application in [false, true] {
            for locked in [false, true] {
                let dir = tempfile::tempdir().unwrap();
                let mut app = App::new(
                    dir.path().into(),
                    dir.path().into(),
                    dir.path().join("layout.json"),
                    true,
                );
                app.locked = locked;
                app.panes
                    .get_mut(&1)
                    .unwrap()
                    .core
                    .presentation
                    .capture_keys = application;
                app.zoom = Some(1);
                key(&mut app, "f", keyboard::Modifiers::ALT);
                assert!(
                    app.workspace().focused_float(),
                    "application={application}, locked={locked}"
                );
                assert!(app.zoom.is_none());
                let float = app.focus().unwrap();
                let core = &mut app.panes.get_mut(&float).unwrap().core;
                core.presentation.capture_keys = application;
                core.feed(b"SAVED_FLOAT");
                app.zoom = Some(float);
                key(&mut app, "f", keyboard::Modifiers::ALT);
                assert!(!app.workspace().show_floats);
                assert_eq!(app.focus(), Some(1));
                assert!(
                    app.zoom.is_none(),
                    "Hidden float must not remain in the zoom layer"
                );
                key(
                    &mut app,
                    "F",
                    keyboard::Modifiers::ALT | keyboard::Modifiers::SHIFT,
                );
                assert!(app.workspace().focused_float());
                assert_eq!(app.focus(), Some(float));
                assert_eq!(app.panes.len(), 2);
                assert!(app.panes[&float].core.plain_text().contains("SAVED_FLOAT"));
                // The menu action must also dismiss zoom, independently of key dispatch.
                app.zoom = Some(float);
                let _ = app.update(Message::ToggleFloats);
                assert!(app.zoom.is_none());
                app.remove(1);
                key(&mut app, "f", keyboard::Modifiers::ALT);
                assert_eq!(app.focus(), Some(float));
                key(&mut app, "f", keyboard::Modifiers::ALT);
                assert!(app.focus().is_none());
                key(&mut app, "f", keyboard::Modifiers::ALT);
                assert_eq!(app.focus(), Some(float));
                assert_eq!(app.panes.len(), 1);
            }
        }
    }
    #[test]
    fn alt_f_respects_dialogs_settings_and_extra_modifiers() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            dir.path().into(),
            dir.path().into(),
            dir.path().join("layout.json"),
            true,
        );
        app.panes
            .get_mut(&1)
            .unwrap()
            .core
            .presentation
            .capture_keys = true;
        for modifier in [keyboard::Modifiers::CTRL, keyboard::Modifiers::LOGO] {
            key(&mut app, "f", keyboard::Modifiers::ALT | modifier);
            assert!(app.workspace().floats.is_empty());
        }
        app.confirm = Some(CloseTarget::Pane(1));
        key(&mut app, "f", keyboard::Modifiers::ALT);
        assert!(app.workspace().floats.is_empty());
        app.confirm = None;
        app.settings_open = true;
        key(&mut app, "f", keyboard::Modifiers::ALT);
        assert!(app.workspace().floats.is_empty());
        app.settings_open = false;
        key(&mut app, "p", keyboard::Modifiers::CTRL);
        assert_eq!(app.mode, ' ', "OpenCode retains Ctrl P");
        key(&mut app, "g", keyboard::Modifiers::CTRL);
        key(&mut app, "p", keyboard::Modifiers::CTRL);
        assert_eq!(app.mode, 'p', "Explicit Lumen mode still works");
        key(&mut app, "f", keyboard::Modifiers::ALT);
        assert!(app.workspace().focused_float());
        assert_eq!(
            app.mode, ' ',
            "Pane modes must not leak across a float toggle"
        );
    }
    #[test]
    fn alt_n_creates_tiled_and_floating_panes_even_when_application_captures_keys() {
        for application in [true, false] {
            for locked in [false, true] {
                let dir = tempfile::tempdir().unwrap();
                let mut app = App::new(
                    dir.path().into(),
                    dir.path().into(),
                    dir.path().join("layout.json"),
                    true,
                );
                app.locked = locked;
                app.panes
                    .get_mut(&1)
                    .unwrap()
                    .core
                    .presentation
                    .capture_keys = application;
                app.panes.get_mut(&1).unwrap().core.feed(b"ORIGINAL_PANE");
                app.zoom = Some(1);
                key(&mut app, "n", keyboard::Modifiers::ALT);
                assert_eq!(
                    app.panes.len(),
                    2,
                    "application={application}, locked={locked}"
                );
                assert!(!app.workspace().focused_float());
                assert_eq!(app.mode, ' ');
                assert!(app.zoom.is_none());
                assert_eq!(app.locked, locked);
                let original = app.focus().unwrap();
                let _ = app.update(Message::Float);
                app.panes
                    .get_mut(&original)
                    .unwrap()
                    .core
                    .presentation
                    .capture_keys = application;
                app.mode = 't';
                key(
                    &mut app,
                    "N",
                    keyboard::Modifiers::ALT | keyboard::Modifiers::SHIFT,
                );
                assert_eq!(app.panes.len(), 3);
                assert_eq!(app.workspace().floats.len(), 2);
                assert!(app.workspace().focused_float());
                assert_ne!(app.focus(), Some(original));
                assert!(app.panes[&1].core.plain_text().contains("ORIGINAL_PANE"));
            }
        }
    }
    #[test]
    fn alt_n_respects_modal_dialogs_and_extra_modifiers() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            dir.path().into(),
            dir.path().into(),
            dir.path().join("layout.json"),
            true,
        );
        app.panes
            .get_mut(&1)
            .unwrap()
            .core
            .presentation
            .capture_keys = true;
        for modifier in [keyboard::Modifiers::CTRL, keyboard::Modifiers::LOGO] {
            key(&mut app, "n", keyboard::Modifiers::ALT | modifier);
            assert_eq!(app.panes.len(), 1);
        }
        app.confirm = Some(CloseTarget::Pane(1));
        key(&mut app, "n", keyboard::Modifiers::ALT);
        assert_eq!(app.panes.len(), 1);
        app.confirm = None;
        app.settings_open = true;
        key(&mut app, "n", keyboard::Modifiers::ALT);
        assert_eq!(app.panes.len(), 1);
        app.settings_open = false;
        key(&mut app, "p", keyboard::Modifiers::CTRL);
        assert_eq!(app.mode, ' ', "OpenCode keeps Ctrl P");
    }
    #[test]
    fn empty_tabs_are_removed_without_retargeting_focus_or_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            dir.path().into(),
            dir.path().into(),
            dir.path().join("layout.json"),
            true,
        );
        let _ = app.update(Message::NewTab);
        let _ = app.update(Message::NewTab);
        app.confirm = Some(CloseTarget::Tab(2));
        app.remove(1);
        assert_eq!(app.workspaces.len(), 2);
        assert_eq!(app.focus(), Some(3));
        assert!(matches!(app.confirm, Some(CloseTarget::Tab(1))));
        app.remove(3);
        assert_eq!(app.focus(), Some(2));
        assert!(app.confirm.is_none());
        app.remove(2);
        assert!(app.workspaces.is_empty() && app.panes.is_empty());
        assert!(app.focus().is_none());
        // Real PTYs can still be shutting down when the last tab disappears.
        for pending in app.cleanup.drain(..) {
            pending.join().unwrap();
        }
        // The event loop must request process exit, not leave an empty tab.
        assert!(app.update(Message::Tick).units() > 0);
        let (done, waiting) = std::sync::mpsc::channel();
        app.cleanup.push(std::thread::spawn(move || {
            waiting.recv().unwrap();
        }));
        assert_eq!(
            app.update(Message::Tick).units(),
            0,
            "Exit terminated pending cleanup"
        );
        done.send(()).unwrap();
        app.cleanup.pop().unwrap().join().unwrap();
        assert!(app.update(Message::Tick).units() > 0);
    }
    #[test]
    fn ctrl_t_switches_workspaces_while_application_keys_are_captured_or_locked() {
        for application in [false, true] {
            for locked in [false, true] {
                let dir = tempfile::tempdir().unwrap();
                let mut app = App::new(
                    dir.path().into(),
                    dir.path().into(),
                    dir.path().join("layout.json"),
                    true,
                );
                app.locked = locked;
                for count in 1..=MAX_WORKSPACES {
                    if count > 1 {
                        let _ = app.update(Message::NewTab);
                    }
                    for pane in app.panes.values_mut() {
                        pane.core.presentation.capture_keys = application;
                    }
                    for active in 0..count {
                        let _ = app.update(Message::Tab(active));
                        let focused = app.focus().unwrap();
                        key(&mut app, "t", keyboard::Modifiers::CTRL);
                        assert_eq!(app.mode, 't');
                        key(&mut app, "l", keyboard::Modifiers::empty());
                        assert_eq!(app.active, (active + 1) % count);
                        assert_eq!(app.mode, ' ');
                        key(&mut app, "t", keyboard::Modifiers::CTRL);
                        key(&mut app, "h", keyboard::Modifiers::empty());
                        assert_eq!(app.active, active);
                        assert_eq!(app.focus(), Some(focused));
                        assert_eq!(app.locked, locked);
                        assert_eq!(app.panes.len(), count);
                    }
                }
                key(&mut app, "t", keyboard::Modifiers::CTRL);
                key(&mut app, "t", keyboard::Modifiers::CTRL);
                assert_eq!(app.mode, ' ');
            }
        }
    }
    #[test]
    fn ctrl_t_respects_dialogs_and_does_not_capture_other_control_shortcuts() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            dir.path().into(),
            dir.path().into(),
            dir.path().join("layout.json"),
            true,
        );
        app.panes
            .get_mut(&1)
            .unwrap()
            .core
            .presentation
            .capture_keys = true;
        app.settings_open = true;
        key(&mut app, "t", keyboard::Modifiers::CTRL);
        assert_eq!(app.mode, ' ');
        app.settings_open = false;
        app.confirm = Some(CloseTarget::Pane(1));
        key(&mut app, "t", keyboard::Modifiers::CTRL);
        assert_eq!(app.mode, ' ');
        app.confirm = None;
        for modifiers in [
            keyboard::Modifiers::CTRL | keyboard::Modifiers::ALT,
            keyboard::Modifiers::CTRL | keyboard::Modifiers::LOGO,
            keyboard::Modifiers::CTRL | keyboard::Modifiers::SHIFT,
        ] {
            key(&mut app, "t", modifiers);
            assert_eq!(app.mode, ' ');
        }
        key(&mut app, "p", keyboard::Modifiers::CTRL);
        assert_eq!(app.mode, ' ');
        key(&mut app, "t", keyboard::Modifiers::CTRL);
        key(&mut app, "x", keyboard::Modifiers::empty());
        assert!(matches!(app.confirm, Some(CloseTarget::Tab(0))));
    }
    #[test]
    fn pane_creation_tabs_and_floats_share_the_new_limits() {
        // An empty runtime deliberately prevents launching real processes here.
        // The smoke suite separately exercises >8 real ConPTY sessions.
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            dir.path().into(),
            dir.path().into(),
            dir.path().join("layout.json"),
            true,
        );
        for _ in 1..MAX_WORKSPACES {
            let _ = app.update(Message::NewTab);
        }
        assert_eq!(app.workspaces.len(), MAX_WORKSPACES);
        let _ = app.update(Message::NewTab);
        assert_eq!(app.workspaces.len(), MAX_WORKSPACES);
        assert!(app.status.contains("16"));
        for _ in MAX_WORKSPACES..MAX_PANES {
            let _ = app.update(Message::NewPane(Axis::Vertical));
        }
        assert_eq!(app.panes.len(), MAX_PANES);
        let _ = app.update(Message::NewPane(Axis::Horizontal));
        let _ = app.update(Message::ToggleFloats);
        assert_eq!(app.panes.len(), MAX_PANES);
        assert!(app.workspaces[app.active].floats.is_empty());
        assert!(app.status.contains("32"));
    }
    #[test]
    #[cfg(windows)]
    #[ignore = "requires an explicit bundled runtime; records real ConPTY exit latency"]
    fn real_shell_exit_latency() {
        use std::time::Instant;
        let root =
            PathBuf::from(std::env::var_os("LUMEN_EXIT_TEST_RUNTIME").expect("runtime directory"));
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("temp")).unwrap();
        let mut app = App::new(
            root,
            dir.path().to_path_buf(),
            dir.path().join("layout.json"),
            true,
        );
        let wait = |app: &mut App, condition: &dyn Fn(&App) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(15);
            while !condition(app) {
                assert!(Instant::now() < deadline, "Shell fixture timed out");
                let _ = app.update(Message::Tick);
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait(&mut app, &|a| a.panes[&1].core.plain_text().contains("PS "));
        let mut timings = Vec::new();
        for mode in ["split", "float", "last"] {
            let id = if mode == "last" {
                1
            } else {
                let _ = app.update(Message::NewPane(Axis::Vertical));
                app.next
            };
            wait(&mut app, &|a| {
                a.panes[&id].core.plain_text().contains("PS ")
            });
            if mode == "float" {
                let _ = app.update(Message::Float);
            }
            let cache = app.panes[&id]
                .session
                .as_ref()
                .unwrap()
                .media_dir
                .path()
                .to_path_buf();
            let started = Instant::now();
            let _ = app.update(Message::Write(id, b"exit\r".to_vec()));
            wait(&mut app, &|a| !a.panes.contains_key(&id));
            let ms = started.elapsed().as_secs_f64() * 1000.;
            println!("EXIT_LATENCY {mode}: {ms:.2} ms");
            timings.push(serde_json::json!({"kind":mode,"milliseconds":ms}));
            assert!(ms < 750., "{mode} exit took {ms:.2} ms (budget: 750 ms)");
            wait(&mut app, &|_| !cache.exists());
            if mode != "last" {
                assert!(app.panes[&1].session.is_some());
            }
            assert!(app.workspaces.iter().all(|w| !w.ids().contains(&id)));
        }
        // Abnormal exits still keep both the final output and exit code visible.
        let _ = app.update(Message::NewTab);
        let id = app.next;
        wait(&mut app, &|a| {
            a.panes[&id].core.plain_text().contains("PS ")
        });
        let _ = app.update(Message::Write(
            id,
            b"[Console]::WriteLine('LUMEN_FAILURE_TAIL'); exit 7\r".to_vec(),
        ));
        wait(&mut app, &|a| a.panes[&id].session.is_none());
        assert!(app.panes[&id]
            .core
            .plain_text()
            .contains("LUMEN_FAILURE_TAIL"));
        assert!(app.panes[&id].error.as_ref().unwrap().contains("Some(7)"));
        app.remove(id);
        if let Some(path) = std::env::var_os("LUMEN_EXIT_TEST_REPORT") {
            std::fs::write(path, serde_json::to_vec_pretty(&timings).unwrap()).unwrap();
        }
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "requires an explicit runtime and a new fixture directory; twelve-shell startup stress"]
    fn real_shell_startup_input_stress() {
        use std::time::Instant;
        let root = PathBuf::from(std::env::var_os("LUMEN_EXIT_TEST_RUNTIME").expect("runtime"));
        let base =
            PathBuf::from(std::env::var_os("LUMEN_STARTUP_TEST_DIR").expect("new test directory"));
        std::fs::create_dir(&base).unwrap();
        for round in 0..5 {
            let dir = base.join(round.to_string());
            std::fs::create_dir_all(dir.join("temp")).unwrap();
            let mut app = App::new(root.clone(), dir.clone(), dir.join("layout.json"), true);
            for _ in 1..12 {
                let _ = app.update(Message::NewPane(Axis::Vertical));
            }
            let deadline = Instant::now() + Duration::from_secs(20);
            while !app
                .panes
                .values()
                .all(|p| p.core.plain_text().contains("PS "))
            {
                assert!(Instant::now() < deadline, "prompt timeout {round}");
                let _ = app.update(Message::Tick);
                std::thread::sleep(Duration::from_millis(20));
            }
            let settle = Instant::now() + Duration::from_millis(700);
            while Instant::now() < settle {
                let _ = app.update(Message::Tick);
                std::thread::sleep(Duration::from_millis(20));
            }
            for id in app.panes.keys().copied().collect::<Vec<_>>() {
                let _ = app.update(Message::Write(id, b"exit\r".to_vec()));
            }
            let deadline = Instant::now() + Duration::from_secs(8);
            while !app.panes.is_empty() && Instant::now() < deadline {
                let _ = app.update(Message::Tick);
                std::thread::sleep(Duration::from_millis(20));
            }
            let remaining: Vec<_> = app.panes.iter().map(|(id, p)| serde_json::json!({
                "id":id,"pid":p.session.as_ref().and_then(|s|s.pid),"text":p.core.plain_text(),"error":p.error
            })).collect();
            std::fs::write(
                dir.join("remaining.json"),
                serde_json::to_vec_pretty(&remaining).unwrap(),
            )
            .unwrap();
            assert!(
                remaining.is_empty(),
                "first command failed in round {round}; see {dir:?}"
            );
            println!("PASS: twelve-shell first command and cleanup, round {round}");
        }
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "requires an explicit Windows runtime; real ConPTY burst and quiet-pane input"]
    fn real_shell_output_burst_keeps_quiet_pane_responsive() {
        use std::time::Instant;
        let root = PathBuf::from(std::env::var_os("LUMEN_EXIT_TEST_RUNTIME").expect("runtime"));
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("temp")).unwrap();
        let mut app = App::new(
            root,
            dir.path().into(),
            dir.path().join("layout.json"),
            true,
        );
        for _ in 1..9 {
            let _ = app.update(Message::NewPane(Axis::Vertical));
        }
        let ready = Instant::now() + Duration::from_secs(20);
        while !app
            .panes
            .values()
            .all(|p| p.core.plain_text().contains("PS "))
        {
            assert!(Instant::now() < ready, "Burst fixture failed to start");
            let _ = app.update(Message::Tick);
            std::thread::sleep(Duration::from_millis(20));
        }
        let quiet = app.next;
        let busy: Vec<_> = app
            .panes
            .keys()
            .copied()
            .filter(|&id| id != quiet)
            .collect();
        for &id in &busy {
            let _ = app.update(Message::Write(
                id,
                b"$lumenLine='LUMEN_BURST '+('x'*384); for($lumenI=0;$lumenI -lt 5000;$lumenI++){[Console]::WriteLine($lumenLine)}; [Console]::WriteLine('LUMEN_BURST_DONE')\r".to_vec(),
            ));
        }
        let first = Instant::now() + Duration::from_secs(8);
        while !app.panes[&busy[0]]
            .core
            .plain_text()
            .lines()
            .any(|line| line.starts_with("LUMEN_BURST xxxx"))
        {
            assert!(Instant::now() < first, "No actual burst output");
            let _ = app.update(Message::Tick);
            std::thread::sleep(Duration::from_millis(20));
        }
        let started = Instant::now();
        let _ = app.update(Message::Write(
            quiet,
            b"[Console]::WriteLine('LUMEN_QUIET_REPLY')\r".to_vec(),
        ));
        let has_line = |app: &App, id, expected| {
            app.panes[&id]
                .core
                .plain_text()
                .lines()
                .any(|line| line.trim() == expected)
        };
        let mut reply_ms = None;
        let mut ticks = vec![];
        while reply_ms.is_none()
            || busy
                .iter()
                .any(|&id| !has_line(&app, id, "LUMEN_BURST_DONE"))
        {
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "Burst did not drain"
            );
            let tick = Instant::now();
            let _ = app.update(Message::Tick);
            ticks.push(tick.elapsed().as_secs_f64() * 1000.);
            if reply_ms.is_none() && has_line(&app, quiet, "LUMEN_QUIET_REPLY") {
                reply_ms = Some(started.elapsed().as_secs_f64() * 1000.);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        ticks.sort_by(f64::total_cmp);
        let reply_ms = reply_ms.unwrap();
        let report = serde_json::json!({
            "busyPanes": busy.len(),
            "linesPerPane": 5000,
            "quietReplyMs": reply_ms,
            "tickP95Ms": ticks[(ticks.len()-1)*95/100],
            "maxTickMs": ticks.last(),
            "sampledTicks": ticks.len(),
        });
        println!("PTY_BURST {report}");
        if let Some(path) = std::env::var_os("LUMEN_IO_STRESS_REPORT") {
            std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
        }
        for id in busy.into_iter().chain([quiet]) {
            app.remove(id);
        }
        assert!(reply_ms < 2000., "Quiet pane reply took {reply_ms:.2} ms");
    }

    #[test]
    fn close_dialog_does_not_retarget_after_process_exit() {
        let mut w = Workspace::new("test".into(), 1);
        w.tree.as_mut().unwrap().split(1, 2, Axis::Vertical);
        let mut app = App {
            panes: BTreeMap::new(),
            workspaces: vec![w],
            active: 0,
            root: PathBuf::new(),
            cwd: PathBuf::new(),
            next: 2,
            mode: ' ',
            locked: false,
            confirm: None,
            zoom: None,
            editor_returns: BTreeMap::new(),
            last_pty_pane: None,
            meter: None,
            wake: wake::Wake::default(),
            pointer: Point::ORIGIN,
            drag: None,
            area: Size::new(800., 600.),
            objects: None,
            status: String::new(),
            version_label: String::new(),
            state_file: PathBuf::new(),
            smoke: None,
            cleanup: vec![],
            testing: true,
            display_scale: 1.,
            monitor_scale: 1.,
            chinese_font: None,
            settings_open: false,
        };
        for id in [1, 2] {
            app.panes.insert(
                id,
                Pane {
                    session: None,
                    core: Core::new(80, 24),
                    error: None,
                },
            );
        }
        let _ = app.update(Message::Close);
        app.remove(1); // asynchronous successful exit while confirmation is open
        assert_eq!(app.focus(), Some(2));
        let _ = app.update(Message::ConfirmClose(true));
        assert!(app.panes.contains_key(&2));
    }
}
#[derive(Clone, Copy)]
enum CloseTarget {
    Pane(Id),
    Tab(usize),
    Window,
}
#[derive(Clone, Debug)]
pub enum Message {
    ObjectResult(String),
    Tick,
    Key(keyboard::Event),
    Write(Id, Vec<u8>),
    Resize(Id, u16, u16),
    Focus(Id),
    Select(Id, f32, f32, bool),
    Scroll(Id, i32),
    MouseWheel(Id, u16, u16, i32, keyboard::Modifiers),
    NewPane(Axis),
    NewTab,
    Tab(usize),
    Float,
    ToggleFloats,
    Zoom,
    DisplayZoom(i32),
    WindowOpened(iced::window::Id),
    MonitorScale(f32),
    ChineseFont(String),
    Settings,
    Close,
    ConfirmClose(bool),
    Paste(Option<String>),
    Pointer(Point),
    Release,
    Drag(Id, bool),
    Area(Size),
    Save,
    CloseWindow,
    RequestCloseWindow,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Screenshot(PathBuf, iced::window::Screenshot),
    #[cfg_attr(not(windows), allow(dead_code))]
    AcceptanceError(String),
}
pub struct App {
    pub panes: BTreeMap<Id, Pane>,
    pub workspaces: Vec<Workspace>,
    pub active: usize,
    root: PathBuf,
    cwd: PathBuf,
    next: Id,
    mode: char,
    locked: bool,
    confirm: Option<CloseTarget>,
    zoom: Option<Id>,
    editor_returns: BTreeMap<Id, EditorReturn>,
    last_pty_pane: Option<Id>,
    pub(crate) meter: Option<crate::diagnostics::Meter>,
    wake: wake::Wake,
    pointer: Point,
    drag: Option<(Id, bool, Point, Rect)>,
    area: Size,
    pub(crate) objects: Option<objects::Picker>,
    status: String,
    version_label: String,
    state_file: PathBuf,
    pub smoke: Option<crate::smoke::Smoke>,
    cleanup: Vec<std::thread::JoinHandle<()>>,
    testing: bool,
    pub display_scale: f64,
    pub monitor_scale: f32,
    pub chinese_font: Option<&'static str>,
    settings_open: bool,
}
impl App {
    fn save_display(&mut self) {
        let settings = crate::display::Settings {
            scale: self.display_scale,
            chinese_font: self.chinese_font.unwrap_or("").into(),
        };
        if let Err(e) = settings.save(&self.state_file.with_file_name("display.json")) {
            self.status = format!("显示设置已生效，保存失败：{e}");
        }
    }
    pub fn new(root: PathBuf, cwd: PathBuf, state_file: PathBuf, testing: bool) -> Self {
        let display = crate::display::Settings::read(&state_file.with_file_name("display.json"));
        let display_scale = display.scale;
        let chinese_font = lumen_platform::fonts::resolve(&display.chinese_font);
        let version_label = crate::display::version_label(&root);
        let mut app = Self {
            panes: BTreeMap::new(),
            workspaces: vec![],
            active: 0,
            root,
            cwd,
            next: 0,
            mode: ' ',
            locked: false,
            confirm: None,
            zoom: None,
            editor_returns: BTreeMap::new(),
            last_pty_pane: None,
            meter: None,
            wake: wake::Wake::default(),
            pointer: Point::ORIGIN,
            drag: None,
            area: Size::new(1200., 700.),
            objects: None,
            status: String::new(),
            version_label,
            state_file,
            smoke: None,
            cleanup: vec![],
            testing,
            display_scale,
            monitor_scale: 1.,
            chinese_font,
            settings_open: false,
        };
        if let Err(e) = app.restore_layout() {
            app.status = format!("布局未恢复：{e}");
        }
        if app.workspaces.is_empty() {
            let id = app.spawn();
            app.workspaces.push(Workspace::new("工作区 1".into(), id));
        }
        app
    }
    fn spawn(&mut self) -> Id {
        self.next += 1;
        let id = self.next;
        let notify = self.wake.callback();
        let mut decoder = lumen_core::graphics::Decoder::default();
        let (session, error) = match Session::spawn_mapped(
            &self.root,
            lumen_platform::DEFAULT_SHELL,
            &self.cwd,
            (100, 30),
            self.testing,
            notify.clone(),
            move |bytes| decoder.prepare(bytes),
        ) {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e)),
        };
        let mut core = Core::new(100, 30);
        core.formulas.on_ready = Some(notify);
        if let Some(s) = &session {
            let _ = std::fs::write(
                s.media_dir.path().join("display-font.json"),
                serde_json::json!({"font": self.chinese_font.unwrap_or("")}).to_string(),
            );
        }
        core.navigation_token = session.as_ref().map(|s| s.navigation_token.clone());
        core.formulas.media_dir = session.as_ref().map(|s| s.media_dir.clone());
        self.panes.insert(
            id,
            Pane {
                session,
                core,
                error,
            },
        );
        id
    }
    fn workspace(&self) -> &Workspace {
        &self.workspaces[self.active]
    }
    fn focus(&self) -> Option<Id> {
        self.workspaces.get(self.active).and_then(|w| w.focus)
    }
    fn remove(&mut self, id: Id) {
        if self.objects.as_ref().is_some_and(|p| p.pane == id) {
            self.objects = None;
        }
        self.editor_returns
            .retain(|&target, jump| target != id && jump.origin != id);
        if let Some(pane) = self.panes.remove(&id) {
            // Remove from the layout now; release the job, media cache and PTY
            // off the event loop so large previews cannot hold up sibling panes.
            if pane.session.is_some() {
                self.cleanup.push(std::thread::spawn(move || drop(pane)));
            }
        }
        for w in &mut self.workspaces {
            w.remove(id);
        }
        // Remove empty tabs while preserving the selected surviving workspace.
        for index in (0..self.workspaces.len()).rev() {
            if self.workspaces[index].ids().is_empty() {
                self.workspaces.remove(index);
                if index < self.active {
                    self.active -= 1;
                }
                if let Some(CloseTarget::Tab(target)) = &mut self.confirm {
                    if *target == index {
                        self.confirm = None;
                    } else if *target > index {
                        *target -= 1;
                    }
                }
            }
        }
        self.active = self.active.min(self.workspaces.len().saturating_sub(1));
        if self.zoom == Some(id) {
            self.zoom = None;
        }
    }
    fn pane_workspace(&self, id: Id) -> Option<usize> {
        self.workspaces
            .iter()
            .position(|workspace| workspace.ids().contains(&id))
    }

    fn editor_focus(&mut self, id: Id, workspace: usize, zoom: Option<Id>, show_floats: bool) {
        self.active = workspace;
        self.zoom = zoom;
        self.mode = ' ';
        self.workspaces[workspace].show_floats = show_floats;
        let _ = self.update(Message::Focus(id));
    }

    fn editor_navigation(&mut self, id: Id, event: EditorNavigation) {
        if self.confirm.is_some()
            || self.settings_open
            || !self.panes.get(&id).is_some_and(|pane| {
                pane.session.is_some() && pane.core.term.mode().contains(TermMode::ALT_SCREEN)
            })
        {
            return;
        }
        let Some(destination) = self.pane_workspace(id) else {
            return;
        };
        match event {
            EditorNavigation::Jumped { origin, ticket } => {
                let Some(source) = self.focus().filter(|&source| source != id) else {
                    return;
                };
                if !self.panes.get(&source).is_some_and(|pane| {
                    pane.core.presentation.capture_keys
                        && pane.session.as_ref().is_some_and(|session| {
                            session
                                .media_dir
                                .path()
                                .file_name()
                                .is_some_and(|name| name == origin.as_str())
                        })
                }) {
                    return;
                }
                // Move a zoomed viewport as a whole. The hidden origin is never resized.
                let zoom = self.zoom.map(|_| id);
                let show = self.workspaces[destination]
                    .floats
                    .iter()
                    .any(|pane| pane.id == id);
                self.editor_returns.insert(
                    id,
                    EditorReturn {
                        origin: source,
                        ticket,
                        origin_zoom: self.zoom,
                        origin_floats: self.workspace().show_floats,
                        destination_floats: self.workspaces[destination].show_floats,
                    },
                );
                self.editor_focus(id, destination, zoom, show);
            }
            EditorNavigation::Return if self.focus() == Some(id) => {
                let Some(jump) = self.editor_returns.remove(&id) else {
                    return;
                };
                let Some(workspace) = self.pane_workspace(jump.origin) else {
                    return;
                };
                let Some(session) = self
                    .panes
                    .get(&jump.origin)
                    .filter(|pane| pane.core.presentation.capture_keys)
                    .and_then(|pane| pane.session.as_ref())
                else {
                    return;
                };
                let notice = session.media_dir.path().join("lcode-return.json");
                self.workspaces[destination].show_floats = jump.destination_floats;
                self.editor_focus(jump.origin, workspace, jump.origin_zoom, jump.origin_floats);
                let _ = std::fs::write(
                    notice,
                    serde_json::json!({"ticket": jump.ticket}).to_string(),
                );
            }
            EditorNavigation::Return => {}
        }
    }
    fn write(&mut self, id: Id, bytes: Vec<u8>) {
        if let Some(p) = self.panes.get_mut(&id) {
            // Neovim owns invalidation. Clearing on every key caused visible flashes.
            p.core.term.scroll_display(Scroll::Bottom);
            if let Some(s) = &p.session {
                if let Err(e) = s.write(bytes) {
                    p.error = Some(e);
                } else if let Some(meter) = &mut self.meter {
                    meter.sent(id);
                }
            }
        }
    }
    pub fn update(&mut self, message: Message) -> Task<Message> {
        if let Some(picker) = &self.objects {
            match &message {
                Message::Key(_)
                | Message::Tick
                | Message::Pointer(_)
                | Message::Release
                | Message::Area(_)
                | Message::MonitorScale(_)
                | Message::ObjectResult(_)
                | Message::Screenshot(_, _)
                | Message::AcceptanceError(_) => (),
                Message::Resize(id, cols, rows)
                    if *id != picker.pane
                        || self
                            .panes
                            .get(id)
                            .is_some_and(|p| (p.core.cols, p.core.rows) == (*cols, *rows)) => {}
                Message::MouseWheel(id, _, _, delta, _) if *id == picker.pane => {
                    if let Some(p) = &mut self.objects {
                        p.wheel(*delta);
                    }
                    return Task::none();
                }
                Message::Paste(_) => return Task::none(),
                _ => self.objects = None,
            }
        }
        self.cleanup.retain(|task| !task.is_finished());
        // Iced can deliver queued pointer/key events before the exit task runs.
        if !(!self.workspaces.is_empty()
            || matches!(message, Message::NewTab | Message::CloseWindow)
            || (matches!(message, Message::Tick) && self.smoke.is_some()))
        {
            return self.exit_when_clean();
        }
        if self.confirm.is_some()
            && !matches!(
                message,
                Message::Tick
                    | Message::Key(_)
                    | Message::ConfirmClose(_)
                    | Message::CloseWindow
                    | Message::WindowOpened(_)
                    | Message::MonitorScale(_)
            )
        {
            return Task::none();
        }
        match message {
            Message::ObjectResult(text) => self.status = text,
            Message::WindowOpened(id) => {
                return iced::window::scale_factor(id).map(Message::MonitorScale);
            }
            Message::MonitorScale(scale) => {
                if scale.is_finite() && scale > 0. {
                    self.monitor_scale = scale;
                }
            }
            Message::Tick => {
                if let Some(meter) = &mut self.meter {
                    meter.frame();
                }
                self.wake.acknowledge();
                const PTY_CHUNKS_PER_TICK: usize = 64;
                let mut closed = vec![];
                let mut editor_events = vec![];
                let mut ids: Vec<_> = self.panes.keys().copied().collect();
                if let Some(previous) = self.last_pty_pane {
                    let next = ids.partition_point(|id| *id <= previous);
                    ids.rotate_left(next);
                }
                let deadline = std::time::Instant::now() + Duration::from_millis(6);
                let mut remaining = PTY_CHUNKS_PER_TICK;
                for id in ids {
                    let pane = self.panes.get_mut(&id).unwrap();
                    for reply in pane.core.feed(&[]) {
                        if let Some(session) = &pane.session {
                            let _ = session.write(reply);
                        }
                    }
                    if pane
                        .session
                        .as_ref()
                        .is_some_and(|session| session.closed.try_recv().is_ok())
                    {
                        closed.push(id);
                        continue;
                    }
                    pane.core.formulas.poll();
                    pane.core.graphics.tick(std::time::Instant::now());
                    let mut end = None;
                    if let Some(session) = &pane.session {
                        for chunk in 0..32 {
                            if remaining == 0
                                || (remaining < PTY_CHUNKS_PER_TICK
                                    && std::time::Instant::now() >= deadline)
                            {
                                self.wake.notify();
                                break;
                            }
                            let Ok(output) = session.output.try_recv() else {
                                break;
                            };
                            self.last_pty_pane = Some(id);
                            if chunk == 31 {
                                self.wake.notify();
                            }
                            remaining -= 1;
                            match output {
                                Output::Bytes(bytes) => {
                                    if let Some(meter) = &mut self.meter {
                                        meter.output(id);
                                    }
                                    for reply in pane.core.apply_batch(bytes) {
                                        if let Err(e) = session.write(reply) {
                                            pane.error = Some(e);
                                        }
                                    }
                                }
                                Output::Error(e) => pane.error = Some(e),
                                Output::Exit(code) => {
                                    end = Some(code);
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(code) = end {
                        pane.core.clear_media();
                        pane.session = None;
                        if code == Some(0) && pane.error.is_none() {
                            closed.push(id);
                        } else {
                            pane.error =
                                Some(format!("Session ended: {code:?}. Ctrl P x to close"));
                        }
                    } else if let Some(event) = pane.core.take_editor_navigation() {
                        editor_events.push((id, event));
                    }
                }
                for id in closed {
                    self.remove(id);
                }
                for (id, event) in editor_events {
                    self.editor_navigation(id, event);
                }
                if let Some(mut smoke) = self.smoke.take() {
                    let task = smoke.step(self);
                    self.smoke = Some(smoke);
                    return task;
                }
            }
            Message::Write(id, bytes) => self.write(id, bytes),
            Message::Settings => self.settings_open = !self.settings_open,
            Message::ChineseFont(font) => {
                self.chinese_font = lumen_platform::fonts::resolve(&font);
                for pane in self.panes.values() {
                    if let Some(s) = &pane.session {
                        if let Err(e) = std::fs::write(
                            s.media_dir.path().join("display-font.json"),
                            serde_json::json!({"font": self.chinese_font.unwrap_or("")})
                                .to_string(),
                        ) {
                            self.status = format!("编辑器字体通知失败：{e}");
                        }
                    }
                }
                self.save_display();
            }
            Message::DisplayZoom(delta) => {
                self.display_scale = if delta == 0 {
                    1.
                } else {
                    ((self.display_scale * 100.).round() + f64::from(delta) * 10.).clamp(75., 250.)
                        / 100.
                };
                self.save_display();
            }
            Message::Resize(id, cols, rows) => {
                if let Some(p) = self.panes.get_mut(&id) {
                    if (p.core.cols, p.core.rows) != (cols, rows) {
                        p.core.resize(cols, rows);
                        if let Some(s) = &p.session {
                            if let Err(e) = s.resize(cols, rows) {
                                p.error = Some(e);
                            }
                        }
                    }
                }
            }
            Message::Focus(id) => {
                let w = &mut self.workspaces[self.active];
                if !w.ids().contains(&id) {
                    return Task::none();
                }
                w.focus = Some(id);
                if let Some(i) = w.floats.iter().position(|f| f.id == id) {
                    let f = w.floats.remove(i);
                    w.floats.push(f);
                }
            }
            Message::Select(id, x, y, start) => {
                if let Some(p) = self.panes.get_mut(&id) {
                    let point = TermPoint::new(
                        Line(
                            y.max(0.).min(p.core.rows as f32 - 1.) as i32
                                - p.core.term.grid().display_offset() as i32,
                        ),
                        Column(x.max(0.).min(p.core.cols as f32 - 1.) as usize),
                    );
                    if start {
                        p.core.term.selection =
                            Some(Selection::new(SelectionType::Simple, point, Side::Left));
                    } else if let Some(selection) = &mut p.core.term.selection {
                        selection.update(point, Side::Right);
                    }
                }
            }
            Message::Scroll(id, lines) => {
                if let Some(p) = self.panes.get_mut(&id) {
                    if p.core.term.mode().contains(TermMode::ALT_SCREEN) {
                        let data = if lines > 0 { b"\x1b[A" } else { b"\x1b[B" };
                        if let Some(s) = &p.session {
                            for _ in 0..lines.unsigned_abs().min(8) {
                                let _ = s.write(data.to_vec());
                            }
                        }
                    } else {
                        p.core.term.scroll_display(Scroll::Delta(lines * 3));
                    }
                }
            }
            Message::MouseWheel(id, x, y, lines, modifiers) => {
                if let Some(p) = self.panes.get(&id) {
                    let mode = *p.core.term.mode();
                    if let Some(bytes) = input::wheel(
                        mode,
                        x.min(p.core.cols - 1),
                        y.min(p.core.rows - 1),
                        lines,
                        modifiers,
                    ) {
                        if let Some(s) = &p.session {
                            let _ = s.write(bytes);
                        }
                    } else if !mode.intersects(TermMode::MOUSE_MODE) && !modifiers.shift() {
                        return self.update(Message::Scroll(id, lines));
                    } else if let Some(p) = self.panes.get_mut(&id) {
                        p.core
                            .term
                            .scroll_display(Scroll::Delta(lines.saturating_mul(3)));
                    }
                }
            }
            Message::NewPane(axis) => {
                if self.panes.len() >= MAX_PANES {
                    self.status = format!("最多 {MAX_PANES} 个终端，请先关闭不需要的窗格");
                    return Task::none();
                }
                let id = self.spawn();
                let w = &mut self.workspaces[self.active];
                w.insert(id, axis);
                self.zoom = None;
            }
            Message::NewTab => {
                if self.panes.len() < MAX_PANES && self.workspaces.len() < MAX_WORKSPACES {
                    let id = self.spawn();
                    self.workspaces.push(Workspace::new(
                        format!("工作区 {}", self.workspaces.len() + 1),
                        id,
                    ));
                    self.active = self.workspaces.len() - 1;
                    self.zoom = None;
                } else {
                    self.status = format!("最多 {MAX_PANES} 个终端、{MAX_WORKSPACES} 个工作区");
                }
            }
            Message::Tab(i) => {
                if i < self.workspaces.len() {
                    self.active = i;
                    self.zoom = None;
                }
            }
            Message::Float => {
                if let Some(id) = self.focus() {
                    self.workspaces[self.active].toggle_float(id);
                    self.zoom = None;
                }
            }
            Message::ToggleFloats => {
                // A zoomed pane otherwise bypasses the floating visibility layer.
                self.zoom = None;
                let w = &mut self.workspaces[self.active];
                if w.floats.is_empty() {
                    if self.panes.len() < MAX_PANES {
                        let id = self.spawn();
                        let w = &mut self.workspaces[self.active];
                        w.add_float(id);
                    } else {
                        self.status = format!("最多 {MAX_PANES} 个终端，请先关闭不需要的窗格");
                    }
                } else {
                    w.show_floats = !w.show_floats;
                    if !w.show_floats {
                        w.focus = w.tree.as_ref().and_then(|t| t.leaves().first().copied());
                    } else {
                        w.focus = w.floats.last().map(|f| f.id);
                    }
                }
            }
            Message::Zoom => {
                self.zoom = if self.zoom.is_some() {
                    None
                } else {
                    self.focus()
                };
            }
            Message::Close => self.confirm = self.focus().map(CloseTarget::Pane),
            Message::RequestCloseWindow => self.confirm = Some(CloseTarget::Window),
            Message::ConfirmClose(yes) => {
                if yes {
                    if let Some(CloseTarget::Window) = self.confirm {
                        self.confirm = None;
                        return self.update(Message::CloseWindow);
                    }
                    if let Some(CloseTarget::Tab(index)) = self.confirm {
                        let ids = self.workspaces[index].ids();
                        for id in ids {
                            self.remove(id);
                        }
                    } else if let Some(CloseTarget::Pane(id)) = self.confirm {
                        self.remove(id);
                    }
                }
                self.confirm = None;
            }
            Message::Paste(Some(text)) => {
                if let Some(id) = self.focus() {
                    let bracketed = self
                        .panes
                        .get(&id)
                        .is_some_and(|p| p.core.term.mode().contains(TermMode::BRACKETED_PASTE));
                    let data = input::paste(&text, bracketed);
                    if data.len() <= 65536 {
                        self.write(id, data);
                    } else {
                        self.status = "粘贴超过 64 KiB，已拒绝".into();
                    }
                }
            }
            Message::Paste(None) => {}
            Message::Key(event) => return self.key(event),
            Message::Pointer(p) => {
                self.pointer = p;
                if let Some((id, resizing, start, original)) = self.drag {
                    let dx = (p.x - start.x) / self.area.width.max(1.);
                    let dy = (p.y - start.y) / self.area.height.max(1.);
                    if let Some(f) = self.workspaces[self.active]
                        .floats
                        .iter_mut()
                        .find(|f| f.id == id)
                    {
                        f.rect = if resizing {
                            Rect {
                                w: (original.w + dx).clamp(0.2, 1. - original.x),
                                h: (original.h + dy).clamp(0.2, 1. - original.y),
                                ..original
                            }
                        } else {
                            Rect {
                                x: (original.x + dx).clamp(0., 1. - original.w),
                                y: (original.y + dy).clamp(0., 1. - original.h),
                                ..original
                            }
                        };
                    }
                }
            }
            Message::Release => self.drag = None,
            Message::Drag(id, resizing) => {
                if let Some(f) = self.workspace().floats.iter().find(|f| f.id == id) {
                    self.drag = Some((id, resizing, self.pointer, f.rect));
                }
                return self.update(Message::Focus(id));
            }
            Message::Area(size) => {
                self.area = size;
            }
            Message::Save => match self.save_layout() {
                Ok(()) => self.status = "布局已保存（原生版独立文件；下次启动建立新进程）".into(),
                Err(e) => self.status = e,
            },
            Message::CloseWindow => {
                self.smoke = None;
                for id in self.panes.keys().copied().collect::<Vec<_>>() {
                    self.remove(id);
                }
                return self.exit_when_clean();
            }
            Message::AcceptanceError(error) => {
                if let Some(smoke) = &mut self.smoke {
                    smoke.screenshot_error = Some(error);
                }
            }
            Message::Screenshot(path, screenshot) => {
                if let Some(smoke) = &mut self.smoke {
                    smoke.colored_pixels = screenshot
                        .rgba
                        .chunks_exact(4)
                        .filter(|p| p[0] > 180 && p[1] < 90 && p[2] < 90)
                        .count();
                    smoke.green_pixels = screenshot
                        .rgba
                        .chunks_exact(4)
                        .filter(|p| p[1] > 150 && p[0] < 90 && p[2] < 100)
                        .count();
                    if let Err(e) = image::save_buffer(
                        &path,
                        &screenshot.rgba,
                        screenshot.size.width,
                        screenshot.size.height,
                        image::ColorType::Rgba8,
                    ) {
                        smoke.screenshot_error = Some(e.to_string());
                    }
                }
            }
        }
        if self.workspaces.is_empty() {
            self.exit_when_clean()
        } else {
            Task::none()
        }
    }
    fn exit_when_clean(&self) -> Task<Message> {
        // Pane removal is immediate. Allow off-thread cache/job destruction to
        // finish before process exit terminates those cleanup threads.
        if self.cleanup.is_empty() {
            iced::exit()
        } else {
            Task::none()
        }
    }
    fn key(&mut self, event: keyboard::Event) -> Task<Message> {
        if let keyboard::Event::KeyPressed {
            key: Key::Named(Named::F12),
            modifiers,
            repeat,
            ..
        } = &event
        {
            if *modifiers == (keyboard::Modifiers::CTRL | keyboard::Modifiers::SHIFT) {
                if !repeat {
                    self.meter = self
                        .meter
                        .is_none()
                        .then(crate::diagnostics::Meter::default);
                }
                return Task::none();
            }
        }
        let keyboard::Event::KeyPressed {
            key,
            modifiers,
            text,
            ..
        } = event
        else {
            return Task::none();
        };
        if self.confirm.is_some() {
            return match key.as_ref() {
                Key::Named(Named::Enter) => self.update(Message::ConfirmClose(true)),
                Key::Named(Named::Escape) => self.update(Message::ConfirmClose(false)),
                _ => Task::none(),
            };
        }
        if self.settings_open {
            if matches!(key.as_ref(), Key::Named(Named::Escape)) {
                self.settings_open = false;
            }
            return Task::none();
        }
        let c = match key.as_ref() {
            Key::Character(c) => c.to_ascii_lowercase(),
            _ => String::new(),
        };
        if modifiers == (keyboard::Modifiers::CTRL | keyboard::Modifiers::SHIFT) && c == "o" {
            self.toggle_objects();
            return Task::none();
        }
        if self.objects.is_some() {
            if modifiers.control() || modifiers.alt() || modifiers.logo() {
                return Task::none();
            }
            return self.object_key(key.as_ref(), &c, modifiers.shift());
        }
        if modifiers.control() && c == "g" {
            self.locked = !self.locked;
            self.mode = ' ';
            return Task::none();
        }
        // Keep a direct way back to the shell even when a floating application
        // owns the other shortcuts, or no tiled pane remains underneath it.
        if !self.settings_open
            && modifiers.alt()
            && !modifiers.control()
            && !modifiers.logo()
            && c == "f"
        {
            self.mode = ' ';
            return self.update(Message::ToggleFloats);
        }
        // Workspace navigation belongs to Lumen even while a TUI owns its keys.
        if modifiers.alt() && !modifiers.control() && !modifiers.logo() && c == "n" {
            self.mode = ' ';
            return self.update(Message::NewPane(Axis::Vertical));
        }
        if modifiers == keyboard::Modifiers::CTRL && c == "t" {
            self.mode = if self.mode == 't' { ' ' } else { 't' };
            return Task::none();
        }
        if self.mode == 't' {
            self.mode = ' ';
            if modifiers.control() || modifiers.alt() || modifiers.logo() {
                return Task::none();
            }
            let direction = match key.as_ref() {
                Key::Named(Named::ArrowLeft) => "h",
                Key::Named(Named::ArrowRight) => "l",
                _ => c.as_str(),
            };
            return match direction {
                "n" => self.update(Message::NewTab),
                "h" => self.update(Message::Tab(
                    (self.active + self.workspaces.len() - 1) % self.workspaces.len(),
                )),
                "l" => self.update(Message::Tab((self.active + 1) % self.workspaces.len())),
                "x" => {
                    self.confirm = Some(CloseTarget::Tab(self.active));
                    Task::none()
                }
                _ => Task::none(),
            };
        }
        let application_keys = self
            .focus()
            .and_then(|id| self.panes.get(&id))
            .is_some_and(|p| p.core.presentation.capture_keys);
        let shortcuts = self.locked == application_keys;
        if shortcuts && modifiers.control() && !modifiers.alt() {
            match c.as_str() {
                "+" | "=" => return self.update(Message::DisplayZoom(1)),
                "-" | "_" => return self.update(Message::DisplayZoom(-1)),
                "0" => return self.update(Message::DisplayZoom(0)),
                "," => return self.update(Message::Settings),
                _ => {}
            }
        }
        let mac_command = cfg!(target_os = "macos") && modifiers.logo();
        if (shortcuts && modifiers.control() && modifiers.shift())
            || (mac_command && modifiers == keyboard::Modifiers::LOGO)
        {
            match c.as_str() {
                "c" => {
                    if let Some(value) = self
                        .focus()
                        .and_then(|id| self.panes.get(&id))
                        .and_then(|p| p.core.term.selection_to_string())
                    {
                        return iced::clipboard::write(value);
                    }
                    return Task::none();
                }
                "v" => return iced::clipboard::read().map(Message::Paste),
                "s" => return self.update(Message::Save),
                _ => {}
            }
        }
        if mac_command {
            return Task::none();
        }
        if shortcuts {
            if modifiers.control() {
                if let Some(mode) = match c.as_str() {
                    "p" => Some('p'),
                    "n" => Some('n'),
                    "h" => Some('h'),
                    _ => None,
                } {
                    self.mode = if self.mode == mode { ' ' } else { mode };
                    return Task::none();
                }
            }
            if modifiers.alt() {
                let direction = match key.as_ref() {
                    Key::Named(Named::ArrowLeft) => "h",
                    Key::Named(Named::ArrowRight) => "l",
                    Key::Named(Named::ArrowUp) => "k",
                    Key::Named(Named::ArrowDown) => "j",
                    _ => c.as_str(),
                };
                match direction {
                    "h" | "j" | "k" | "l" => {
                        return self
                            .focus()
                            .and_then(|id| self.workspace().neighbor(id, direction))
                            .map(|id| self.update(Message::Focus(id)))
                            .unwrap_or_else(Task::none);
                    }
                    _ => {}
                }
            }
            if self.mode != ' ' {
                if matches!(key.as_ref(), Key::Named(Named::Escape | Named::Enter)) {
                    self.mode = ' ';
                    return Task::none();
                }
                let direction = match key.as_ref() {
                    Key::Named(Named::Tab) => "p",
                    Key::Named(Named::ArrowLeft) => "h",
                    Key::Named(Named::ArrowRight) => "l",
                    Key::Named(Named::ArrowUp) => "k",
                    Key::Named(Named::ArrowDown) => "j",
                    _ => c.as_str(),
                };
                let action = match (self.mode, direction) {
                    ('p', "r" | "n") => Some(Message::NewPane(Axis::Vertical)),
                    ('p', "d") => Some(Message::NewPane(Axis::Horizontal)),
                    ('p', "e") => Some(Message::Float),
                    ('p', "w") => Some(Message::ToggleFloats),
                    ('p', "f") => Some(Message::Zoom),
                    ('p', "x") => Some(Message::Close),
                    ('p', "p") => self
                        .focus()
                        .and_then(|id| self.workspace().cycle(id, modifiers.shift()))
                        .map(Message::Focus),
                    ('p', "h" | "j" | "k" | "l") => self
                        .focus()
                        .and_then(|id| self.workspace().neighbor(id, direction))
                        .map(Message::Focus),
                    ('h', "h" | "j" | "k" | "l") => {
                        if let Some(id) = self.focus() {
                            let other = self.workspace().neighbor(id, direction);
                            let w = &mut self.workspaces[self.active];
                            if let Some(f) = w.floats.iter_mut().find(|f| f.id == id) {
                                match direction {
                                    "h" => f.rect.x = (f.rect.x - 0.05).max(0.),
                                    "l" => f.rect.x = (f.rect.x + 0.05).min(1. - f.rect.w),
                                    "k" => f.rect.y = (f.rect.y - 0.05).max(0.),
                                    _ => f.rect.y = (f.rect.y + 0.05).min(1. - f.rect.h),
                                }
                            } else if let (Some(t), Some(other)) = (&mut w.tree, other) {
                                if t.leaves().contains(&other) {
                                    t.swap(id, other);
                                }
                            }
                        }
                        None
                    }
                    ('n', "h" | "j" | "k" | "l" | "+" | "-") => {
                        if let Some(id) = self.focus() {
                            let delta = if matches!(direction, "h" | "k" | "-") {
                                -0.05
                            } else {
                                0.05
                            };
                            let w = &mut self.workspaces[self.active];
                            if let Some(f) = w.floats.iter_mut().find(|f| f.id == id) {
                                f.rect.w = (f.rect.w + delta).clamp(0.2, 1. - f.rect.x);
                                f.rect.h = (f.rect.h + delta).clamp(0.2, 1. - f.rect.y);
                            } else if let Some(t) = &mut w.tree {
                                t.resize(id, delta);
                            }
                        }
                        None
                    }
                    _ => None,
                };
                if self.mode == 'p' {
                    self.mode = ' ';
                }
                return action.map(|m| self.update(m)).unwrap_or_else(Task::none);
            }
        }
        if let Some(id) = self.focus() {
            let app = self
                .panes
                .get(&id)
                .is_some_and(|p| p.core.term.mode().contains(TermMode::APP_CURSOR));
            if let Some(bytes) = input::encode(&key, text.as_deref(), modifiers, app) {
                self.write(id, bytes);
            }
        }
        Task::none()
    }
    fn visible(&self, id: Id) -> bool {
        if let Some(zoom) = self.zoom {
            return id == zoom;
        }
        self.workspaces.get(self.active).is_some_and(|w| {
            w.tree.as_ref().is_some_and(|t| t.contains(id))
                || (w.show_floats && w.floats.iter().any(|f| f.id == id))
        })
    }
    fn needs_tick(&self) -> bool {
        !self.cleanup.is_empty()
            || self.panes.iter().any(|(&id, p)| {
                p.core.has_pending_frame() || (p.core.is_animating() && self.visible(id))
            })
    }
    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![self.wake.subscription()];
        #[cfg(target_os = "macos")]
        if self.smoke.is_some() {
            subscriptions.push(iced::time::every(Duration::from_millis(20)).map(|_| Message::Tick));
        }
        #[cfg(windows)]
        if let Some(smoke) = &self.smoke {
            if smoke.benchmark_frames() {
                subscriptions = vec![iced::window::frames().map(|_| Message::Tick)];
            } else if smoke.is_performance_probe() {
                // The test watchdog contributes one redraw per second to idleDraws.
                subscriptions
                    .push(iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
            } else {
                // Scripted steps use elapsed time even with a completely idle shell.
                subscriptions =
                    vec![iced::time::every(Duration::from_millis(20)).map(|_| Message::Tick)];
            }
        }
        if self.meter.is_some() {
            subscriptions = vec![iced::window::frames().map(|_| Message::Tick)];
        } else if self.smoke.is_none() && self.needs_tick() {
            subscriptions.push(iced::time::every(Duration::from_millis(16)).map(|_| Message::Tick));
        }
        if self.drag.is_some()
            || (self.zoom.is_none()
                && self
                    .workspaces
                    .get(self.active)
                    .is_some_and(|w| w.show_floats && !w.floats.is_empty()))
        {
            subscriptions.push(iced::event::listen_with(|event, _, _| match event {
                Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::Pointer(position))
                }
                Event::Mouse(iced::mouse::Event::ButtonReleased(_)) => Some(Message::Release),
                _ => None,
            }));
        }
        subscriptions.push(iced::event::listen_with(|event, status, id| match event {
            Event::Window(iced::window::Event::Opened { .. }) => Some(Message::WindowOpened(id)),
            Event::Window(iced::window::Event::Rescaled(scale)) => {
                Some(Message::MonitorScale(scale))
            }
            Event::Keyboard(e) if status == iced::event::Status::Ignored => Some(Message::Key(e)),
            Event::Window(iced::window::Event::CloseRequested) => Some(Message::RequestCloseWindow),
            _ => None,
        }));
        Subscription::batch(subscriptions)
    }
    pub fn view(&self) -> Element<'_, Message> {
        if self.workspaces.is_empty() {
            return Space::new().into();
        }
        let mut tabs = row![].spacing(5).align_y(iced::Alignment::Center);
        for (i, w) in self.workspaces.iter().enumerate() {
            let active = i == self.active;
            tabs = tabs.push(
                button(
                    row![
                        text(format!("{:02}", i + 1)).size(10).color(if active {
                            chrome::ACCENT
                        } else {
                            chrome::MUTED
                        }),
                        text(&w.name).size(12),
                    ]
                    .spacing(9)
                    .align_y(iced::Alignment::Center),
                )
                .padding([5, 12])
                .style(move |theme, status| chrome::tab(theme, status, active))
                .on_press(Message::Tab(i)),
            );
        }
        let tabs = container(
            row![
                text("LUMEN").size(11).color(chrome::ACCENT),
                text("/").size(16).color(chrome::LINE),
                scrollable(tabs)
                    .direction(scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::new()
                    ))
                    .width(Length::Fill),
                button(text("+").size(17))
                    .padding([2, 10])
                    .style(chrome::quiet)
                    .on_press(Message::NewTab),
                button(text("设置").size(12))
                    .padding([5, 12])
                    .style(chrome::quiet)
                    .on_press(Message::Settings),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center),
        )
        .padding([5, 14])
        .style(chrome::bar);
        let content = responsive(|size| {
            let mut layers = vec![container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .into()];
            let mut rects = vec![];
            if let Some(id) = self.zoom {
                rects.push((
                    id,
                    Rect {
                        x: 0.,
                        y: 0.,
                        w: size.width,
                        h: size.height,
                    },
                ));
            } else if let Some(t) = &self.workspace().tree {
                t.rects(
                    Rect {
                        x: 0.,
                        y: 0.,
                        w: size.width,
                        h: size.height,
                    },
                    &mut rects,
                );
            }
            for (id, r) in rects {
                if self.panes.contains_key(&id) {
                    layers.push(
                        pin(self.pane(id, r.w.max(30.), r.h.max(30.), false, size))
                            .position(Point::new(r.x, r.y))
                            .into(),
                    );
                }
            }
            if self.zoom.is_none() && self.workspace().show_floats {
                for f in &self.workspace().floats {
                    layers.push(
                        pin(self.pane(
                            f.id,
                            (f.rect.w * size.width).max(30.),
                            (f.rect.h * size.height).max(60.),
                            true,
                            size,
                        ))
                        .position(Point::new(f.rect.x * size.width, f.rect.y * size.height))
                        .into(),
                    );
                }
            }
            if let Some(meter) = &self.meter {
                let label = if meter.label.is_empty() {
                    "GPU   正在采样…"
                } else {
                    &meter.label
                };
                layers.push(
                    pin(container(text(label).size(12).color(chrome::ACCENT))
                        .padding([9, 13])
                        .style(chrome::card))
                    .position(Point::new((size.width - 290.).max(0.), 12.))
                    .into(),
                );
            }
            if self.settings_open {
                layers.push(opaque(
                    container(self.settings_panel())
                        .padding(16)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill)
                        .style(|_| container::Style {
                            background: Some(Color::from_rgba(0., 0., 0., 0.42).into()),
                            ..Default::default()
                        }),
                ));
            }
            if self.confirm.is_some() {
                layers.push(opaque(
                    container(
                        container(
                            column![
                                text("关闭窗口").size(20),
                                text("这会终止窗口中的进程，未保存内容可能丢失。").size(13),
                                row![
                                    button(text("取消 / Esc").size(12))
                                        .padding([8, 14])
                                        .style(chrome::quiet)
                                        .on_press(Message::ConfirmClose(false)),
                                    button(text("确认关闭 / Enter").size(12))
                                        .padding([8, 14])
                                        .style(chrome::control)
                                        .on_press(Message::ConfirmClose(true))
                                ]
                                .spacing(12)
                            ]
                            .spacing(18),
                        )
                        .padding(24)
                        .max_width(480)
                        .style(chrome::card),
                    )
                    .padding(16)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Color::from_rgba(0., 0., 0., 0.42).into()),
                        ..Default::default()
                    }),
                ));
            }
            stack(layers).into()
        });
        let application_keys = self
            .focus()
            .and_then(|id| self.panes.get(&id))
            .is_some_and(|p| p.core.presentation.capture_keys);
        let mode = if self.locked ^ application_keys {
            "LOCKED".into()
        } else {
            match self.mode {
                'p' => "PANE",
                't' => "TAB",
                'n' => "RESIZE",
                'h' => "MOVE",
                _ => "NORMAL",
            }
            .to_string()
        };
        let label = if self.objects.is_some() {
            "OBJECT"
        } else if application_keys && !self.locked {
            "OpenCode"
        } else {
            &mode
        };
        let object_hint = self.objects.as_ref().map(objects::Picker::hint);
        let hint = if let Some(hint) = object_hint.as_deref() {
            hint
        } else if application_keys && !self.locked {
            "Ctrl P  命令菜单    Ctrl T  标签    Alt N  新建    Alt F  浮窗    Ctrl G  窗格操作"
        } else {
            "Ctrl P  窗格    Alt F  浮窗    Ctrl Shift O  对象    Ctrl ,  设置"
        };
        let badge = container(text(label.to_owned()).size(10).color(chrome::ACCENT))
            .padding([2, 7])
            .style(|_| container::Style {
                background: Some(chrome::RAISED.into()),
                border: iced::Border {
                    radius: 4.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
        let footer = container(
            row![
                badge,
                text(hint.to_owned())
                    .size(11)
                    .wrapping(iced::widget::text::Wrapping::None)
                    .color(chrome::MUTED),
                Space::new().width(Length::Fill),
                text(&self.status)
                    .size(10)
                    .wrapping(iced::widget::text::Wrapping::None)
                    .color(chrome::MUTED),
                button(text(format!("{:.0}%", self.display_scale * 100.)).size(10))
                    .padding([1, 6])
                    .style(chrome::quiet)
                    .on_press(Message::Settings),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center),
        )
        .padding([3, 12])
        .style(chrome::bar);
        column![tabs, content, footer].into()
    }
    fn settings_panel(&self) -> Element<'_, Message> {
        let secondary = chrome::control;
        let header = row![
            column![
                text("设置").size(22).color(chrome::TEXT),
                text(self.version_label.as_str())
                    .size(12)
                    .color(chrome::MUTED)
            ]
            .spacing(5),
            Space::new().width(Length::Fill),
            button(text("完成").size(12))
                .padding([7, 14])
                .style(chrome::quiet)
                .on_press(Message::Settings)
        ]
        .align_y(iced::Alignment::Center);
        let zoom = row![
            text("显示缩放").size(13).width(Length::Fill),
            button("−")
                .style(secondary)
                .on_press(Message::DisplayZoom(-1)),
            button(text(format!("{:.0}%", self.display_scale * 100.)).size(12))
                .style(chrome::quiet)
                .on_press(Message::DisplayZoom(0)),
            button("+")
                .style(secondary)
                .on_press(Message::DisplayZoom(1))
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let font = row![
            text("中文字体").size(13).width(100),
            pick_list(
                lumen_platform::fonts::chinese_families(),
                self.chinese_font,
                |name| Message::ChineseFont(name.to_string())
            )
            .placeholder("自动选择")
            .width(Length::Fill),
            button(text("默认").size(12))
                .style(chrome::quiet)
                .on_press(Message::ChineseFont(String::new()))
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        let sample = container(
            column![
                text("中文排版 · 数学公式 · 终端")
                    .size(18)
                    .font(iced::Font {
                        family: self
                            .chinese_font
                            .map(iced::font::Family::Name)
                            .unwrap_or(iced::font::Family::SansSerif),
                        ..iced::Font::DEFAULT
                    }),
                text("Aa  0123456789    /    Lumen")
                    .size(12)
                    .color(chrome::MUTED)
            ]
            .spacing(8),
        )
        .padding(16)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(chrome::BASE.into()),
            border: iced::Border {
                radius: 7.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        let panes = row![
            button(text("左右分屏").size(12))
                .style(secondary)
                .on_press(Message::NewPane(Axis::Vertical)),
            button(text("上下分屏").size(12))
                .style(secondary)
                .on_press(Message::NewPane(Axis::Horizontal)),
            button(text("浮动 / 平铺").size(12))
                .style(secondary)
                .on_press(Message::Float),
            button(text("显示 / 隐藏浮窗").size(12))
                .style(secondary)
                .on_press(Message::ToggleFloats),
            button(text("放大窗格").size(12))
                .style(secondary)
                .on_press(Message::Zoom),
            button(text("关闭窗格").size(12))
                .style(secondary)
                .on_press(Message::Close),
            button(text("保存布局").size(12))
                .style(secondary)
                .on_press(Message::Save),
        ]
        .spacing(8)
        .wrap();
        container(scrollable(
            column![
                header,
                text("外观").size(12).color(chrome::ACCENT),
                zoom,
                font,
                sample,
                text("窗口与布局").size(12).color(chrome::ACCENT),
                panes,
                text("Ctrl + / − 调整缩放 · Ctrl 0 重置 · Esc 关闭设置")
                    .size(11)
                    .color(chrome::MUTED),
            ]
            .spacing(18),
        ))
        .padding(24)
        .max_width(640)
        .max_height(560)
        .style(chrome::card)
        .into()
    }
    fn pane(
        &self,
        id: Id,
        width: f32,
        height: f32,
        floating: bool,
        workspace_size: Size,
    ) -> Element<'_, Message> {
        let Some(p) = self.panes.get(&id) else {
            return Space::new().into();
        };
        let focused = self.focus() == Some(id) && self.confirm.is_none() && !self.settings_open;
        let terminal = TerminalView {
            sampling: self.meter.is_some(),
            fixture: self.testing,
            picker: self.objects.as_ref().filter(|p| focused && p.pane == id),
            id,
            core: &p.core,
            focused,
            workspace_size,
            zoom_shortcuts: !self.locked,
            chinese_font: self.chinese_font,
            pixel_scale: self.monitor_scale * self.display_scale as f32,
        };
        let mut body = column![];
        if floating {
            let title = if p.core.presentation.capture_keys {
                "OpenCode".to_owned()
            } else if !p.core.title.trim().is_empty() {
                p.core.title.clone()
            } else {
                "终端".to_owned()
            };
            let title: String = title.chars().take(55).collect();
            let drag = mouse_area(
                container(
                    row![
                        text("•").size(13).color(if focused {
                            chrome::ACCENT
                        } else {
                            chrome::MUTED
                        }),
                        text(title).size(12),
                        text(format!("/ {id:02}")).size(10).color(chrome::MUTED),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 12]),
            )
            .on_press(Message::Drag(id, false));
            body = body.push(
                container(
                    row![
                        drag,
                        button(text("收起").size(10))
                            .padding([4, 10])
                            .style(chrome::quiet)
                            .on_press(Message::ToggleFloats)
                    ]
                    .align_y(iced::Alignment::Center),
                )
                .style(chrome::bar),
            );
        }
        body = body.push(terminal);
        if let Some(error) = &p.error {
            body = body.push(text(error).size(12).color(Color::from_rgb8(240, 150, 140)));
        }
        if floating {
            body = body.push(
                mouse_area(
                    container(row![
                        Space::new().width(Length::Fill),
                        text("···").size(10).color(chrome::MUTED)
                    ])
                    .padding([0, 10])
                    .height(10)
                    .style(chrome::bar),
                )
                .on_press(Message::Drag(id, true)),
            );
        }
        container(body)
            .width(width)
            .height(height)
            .padding(1)
            .clip(true)
            .style(move |_| chrome::pane(floating, focused))
            .into()
    }
    fn save_layout(&self) -> Result<(), String> {
        let parent = self.state_file.parent().ok_or("Invalid state path")?;
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        // User-triggered save only, independent of stable WebView storage.
        let file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(
            file.as_file(),
            &Snapshot {
                version: 1,
                active: self.active,
                workspaces: self.workspaces.clone(),
            },
        )
        .map_err(|e| e.to_string())?;
        file.persist(&self.state_file).map_err(|e| e.to_string())?;
        Ok(())
    }
    fn restore_layout(&mut self) -> Result<(), String> {
        use std::io::Read;
        let file = match std::fs::File::open(&self.state_file) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.to_string()),
        };
        let mut bytes = vec![];
        file.take(65537)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        let mut saved = Snapshot::decode(&bytes)?;
        let mut ids = BTreeMap::new();
        for w in &saved.workspaces {
            for old in w.ids() {
                ids.insert(old, self.spawn());
            }
        }
        for w in &mut saved.workspaces {
            w.remap(&ids);
        }
        self.workspaces = saved.workspaces;
        self.active = saved.active;
        self.status = "已恢复原生布局；Shell 为新进程，编辑内容需自行保存".into();
        Ok(())
    }
    #[cfg(windows)]
    pub fn settings_open_for_test(&self) -> bool {
        assert!(self.testing);
        self.settings_open
    }
    #[cfg(windows)]
    pub fn restart_for_test(&self) -> Self {
        assert!(self.testing);
        Self::new(
            self.root.clone(),
            self.cwd.clone(),
            self.state_file.clone(),
            true,
        )
    }
}
