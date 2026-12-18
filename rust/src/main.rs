mod engine;
mod files;
mod mac;
use engine::*;
#[cfg(feature = "gpui-ui")]
use gpui::{prelude::*, *};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
const COMMANDS: [&str; 4] = ["apps", "files", "calculator", "settings"];
fn home() -> PathBuf {
    std::env::var_os("HOME").unwrap().into()
}
const VARIANT: &str = if cfg!(feature = "gpui-ui") {
    "Rust"
} else {
    "AppKit"
};
const QUIT: &str = if cfg!(feature = "gpui-ui") {
    "Quit Wisp Rust"
} else {
    "Quit Wisp"
};
fn dir() -> PathBuf {
    home().join(format!("Library/Application Support/Wisp {VARIANT}"))
}
fn save<T: serde::Serialize>(file: &str, v: &T) {
    if let Ok(bytes) = serde_json::to_vec_pretty(v) {
        let tmp = dir().join(format!("{file}.tmp"));
        if fs::write(&tmp, bytes).is_ok() {
            let _ = fs::rename(tmp, dir().join(file));
        }
    }
}
fn read<T: serde::de::DeserializeOwned + Default>(file: &str) -> T {
    fs::read(dir().join(file))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
#[derive(Clone)]
struct Row {
    name: String,
    kind: &'static str,
    path: String,
    card: Option<ResultCard>,
}
impl Row {
    fn new(name: &str, kind: &'static str, path: &str) -> Self {
        Self {
            name: name.into(),
            kind,
            path: path.into(),
            card: None,
        }
    }
    fn id(&self) -> String {
        format!(
            "{}{}",
            self.kind,
            if matches!(self.kind, "App" | "File") {
                &self.path
            } else {
                &self.name
            }
        )
    }
}
fn scan() -> Vec<Row> {
    fn walk(dir: &Path, depth: u8, v: &mut Vec<Row>) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if let Some(app) = name.strip_suffix(".app") {
                v.push(Row::new(app, "App", &e.path().to_string_lossy()))
            } else if depth > 0 && !name.contains('.') && e.path().is_dir() {
                walk(&e.path(), depth - 1, v)
            }
        }
    }
    let mut v = vec![];
    for p in [
        PathBuf::from("/Applications"),
        "/System/Applications".into(),
        home().join("Applications"),
    ] {
        walk(&p, 2, &mut v)
    }
    walk(Path::new("/System/Library/CoreServices"), 0, &mut v);
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}
enum Event {
    Activated,
    Hot(usize),
    Edit,
    Hide,
    Move(i32),
    Choose(bool),
    #[cfg(not(feature = "gpui-ui"))]
    Click(usize),
    Files(u64, Vec<String>),
    Rates(Rates),
    Gather,
    Test(u8),
}
struct Wisp {
    active: Vec<String>,
    native: mac::Native,
    apps: Vec<Row>,
    files: Vec<Row>,
    rows: Vec<Row>,
    pos: usize,
    p: Settings,
    rank: Rank,
    rates: Rates,
    input: String,
    draft: String,
    tx: async_channel::Sender<Event>,
    file_search: Option<files::Service>,
    query_id: u64,
    files_pending: bool,
}
impl Wisp {
    #[cfg(not(feature = "gpui-ui"))]
    fn visible(&self) -> (usize, &[Row]) {
        mac::appkit::page(&self.rows, self.pos, self.native.page_start(self.query_id))
    }
    #[cfg(feature = "gpui-ui")]
    fn visible(&self) -> (usize, &[Row]) {
        let start = self
            .pos
            .saturating_sub(5)
            .min(self.rows.len().saturating_sub(7));
        (start, &self.rows[start..self.rows.len().min(start + 7)])
    }
    #[cfg(not(feature = "gpui-ui"))]
    fn suggestions(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.p.enabled("apps") {
            let mut candidates = self
                .apps
                .iter()
                .filter_map(|row| {
                    if row.path.starts_with("/System/Library/")
                        && !row.path.ends_with("/Finder.app")
                    {
                        return None;
                    }
                    let mut score = self.rank.suggestion(&row.id(), self.p.adaptive);
                    if let Some(i) = self.active.iter().position(|p| p == &row.path) {
                        score += if i == 0 { 1 } else { 40 - i.min(39) as i32 };
                    }
                    (score > 0).then_some((score, row))
                })
                .collect::<Vec<_>>();
            candidates.sort_by_key(|(score, _)| -score);
            rows.extend(candidates.into_iter().take(5).map(|(_, r)| r.clone()));
        }

        rows
    }
    fn search(&mut self, s: String) {
        let mode = COMMANDS
            .into_iter()
            .find(|k| s.starts_with(&format!("{k} ")))
            .unwrap_or("");
        let q = s[if mode.is_empty() { 0 } else { mode.len() + 1 }..].trim();
        let calculation = if ["", "calculator"].contains(&mode) && self.p.enabled("calculator") {
            result_card(q, &self.rates)
        } else {
            None
        };
        if s != self.input {
            self.pos = 0;
            self.files.clear();
            self.input = s.clone();
            self.query_id += 1;
            self.files_pending = false;
            if let Some(service) = &self.file_search {
                let lookup = calculation.is_none()
                    && ["", "files"].contains(&mode)
                    && (2..128).contains(&q.len());
                let sent = service.query(lookup.then_some((self.query_id, q)));
                self.files_pending = lookup && sent;
            }
        }
        #[cfg(not(feature = "gpui-ui"))]
        if s.is_empty() {
            self.rows = self.suggestions();
            self.pos = self.pos.min(self.rows.len().saturating_sub(1));
            return;
        }
        let mut pool = vec![];
        if mode == "settings" {
            for k in [
                #[cfg(not(feature = "gpui-ui"))]
                "Appearance",
                "Adaptive ranking",
                "Launch at login",
                "Light appearance",
                "Edit configuration",
                "Reload configuration",
                "Export settings",
                "Import settings",
                QUIT,
            ] {
                pool.push(Row::new(k, "Setting", ""))
            }
            for k in &COMMANDS[..COMMANDS.len() - 1] {
                pool.push(Row::new(&format!("Enable {k}"), "Setting", ""))
            }
        } else if !s.is_empty() {
            if ["", "apps"].contains(&mode) && self.p.enabled("apps") {
                pool.extend(self.apps.iter().cloned())
            }
        }
        let mut scored = pool
            .into_iter()
            .filter_map(|r| Some((self.rank.score(&r.name, &r.id(), q, &self.p)?, r)))
            .collect::<Vec<_>>();
        scored.sort_by_key(|r| -r.0);
        self.rows = scored.into_iter().map(|x| x.1).collect();
        if q.is_empty() && mode == "apps" {
            self.rows
                .sort_by_key(|r| match self.active.iter().position(|p| *p == r.path) {
                    Some(0) => 201,
                    Some(i) => i + 65,
                    None => 200,
                });
        }
        if let Some(card) = calculation {
            let mut answer = Row::new(&card.value, "Copy", "");
            answer.card = Some(card);
            self.rows.insert(0, answer);
        }
        if self.p.enabled("files") {
            self.rows.extend(self.files.iter().cloned());
        }
        #[cfg(not(feature = "gpui-ui"))]
        if mode.is_empty() {
            // Keep the strongest match first. Headers never enter the keyboard selection.
            let first = self.rows.first().map(|r| r.kind).unwrap_or("");
            self.rows.sort_by_key(|r| {
                if r.kind == first {
                    0
                } else {
                    match r.kind {
                        "App" => 1,
                        "File" => 2,
                        _ => 4,
                    }
                }
            });
            if !self.files.is_empty() && first == "App" {
                let mut count = 0;
                self.rows.retain(|r| {
                    if r.kind == "App" {
                        count += 1;
                        count <= 5
                    } else {
                        true
                    }
                });
            }
        }
        self.pos = self.pos.min(self.rows.len().saturating_sub(1));
    }
    fn hide(&mut self) {
        if let Some(service) = &self.file_search {
            service.query(None);
            self.query_id += 1;
            self.files_pending = false;
        }
        self.native.hide();
    }
    fn show(&mut self, s: String) {
        self.present(s, false);
    }
    fn present(&mut self, s: String, controls: bool) {
        self.pos = 0;
        // A dismissed file query was cancelled. Resubmit it even if unchanged.
        self.input.clear();
        self.files.clear();
        self.search(s.clone());
        #[cfg(not(feature = "gpui-ui"))]
        self.native.motion_start(self);
        self.native.layout(self.visible().1);
        self.native.show(
            &s,
            #[cfg(not(feature = "gpui-ui"))]
            controls.then_some(self.p.look),
        );
        let _ = self.tx.try_send(Event::Gather);
    }
    fn detail(&self, r: &Row) -> &'static str {
        if r.kind != "Setting" {
            return r.kind;
        }
        let on = match r.name.as_str() {
            "Adaptive ranking" => self.p.adaptive,
            "Launch at login" => mac::logged_in(),
            "Light appearance" => self.p.appearance == "light",
            k if k.starts_with("Enable ") => self.p.enabled(&k[7..]),
            _ => return r.kind,
        };
        if on { "On" } else { "Off" }
    }
    fn configure_files(&mut self) {
        if self.p.enabled("files") {
            self.file_search
                .get_or_insert_with(|| files::Service::start(home(), self.tx.clone()));
        } else {
            self.file_search = None;
            self.query_id += 1;
            self.files_pending = false;
            self.files.clear();
        }
    }
    fn settings(&mut self, k: &str) {
        let config = dir().join("settings.json");
        match k {
            #[cfg(not(feature = "gpui-ui"))]
            "Appearance" => {
                self.present(String::new(), true);
                return;
            }
            "Adaptive ranking" => self.p.adaptive = !self.p.adaptive,
            "Light appearance" => {
                self.p.appearance = if self.p.appearance == "dark" {
                    "light"
                } else {
                    "dark"
                }
                .into()
            }
            "Launch at login" => {
                if mac::login(!mac::logged_in()) {
                    self.p.launch_at_login = mac::logged_in()
                }
            }
            "Edit configuration" => {
                self.hide();
                mac::open(&config.to_string_lossy());
                return;
            }
            "Reload configuration" | "Import settings" => {
                let path = if k.starts_with("Import") {
                    self.hide();
                    let Some(file) = mac::dialog(false) else {
                        return;
                    };
                    file
                } else {
                    config
                };
                if let Some(p) = fs::read(path)
                    .ok()
                    .and_then(|v| serde_json::from_slice(&v).ok())
                {
                    self.p = p;
                    self.p.retain_supported_modes();
                } else {
                    return;
                }
            }
            "Export settings" => {
                self.hide();
                if let Some(file) = mac::dialog(true) {
                    let _ = fs::write(file, serde_json::to_vec_pretty(&self.p).unwrap());
                }
                return;
            }
            QUIT => std::process::exit(0),
            _ => {
                let key = &k[7..];
                if self.p.enabled(key) {
                    self.p.disabled.push(key.into())
                } else {
                    self.p.disabled.retain(|s| s != key)
                }
            }
        }
        save("settings.json", &self.p);
        self.configure_files();
        self.native.configure(&self.p);
        self.search(self.input.clone())
    }
    fn choose(&mut self, reveal: bool) {
        let Some(r) = self.rows.get(self.pos).cloned() else {
            return;
        };
        if reveal && !["App", "File"].contains(&r.kind) {
            return;
        }
        match r.kind {
            "Setting" => return self.settings(&r.name),
            "Copy" => {
                self.hide();
                mac::copy(&r.name);
                return;
            }
            _ => {}
        }
        self.hide();
        if reveal {
            return mac::reveal(&r.path);
        }
        if r.kind == "App" {
            let q = COMMANDS
                .iter()
                .find_map(|k| self.input.strip_prefix(&format!("{k} ")))
                .unwrap_or(&self.input);
            self.rank.record(&r.id(), q, self.p.adaptive);
            save("rank.json", &self.rank)
        }
        mac::open(&r.path)
    }
    fn event(
        &mut self,
        e: Event,
        #[cfg(feature = "gpui-ui")] window: &mut Window,
        #[cfg(feature = "gpui-ui")] cx: &mut Context<Self>,
    ) {
        match e {
            Event::Test(i) => {
                if i > 0 {
                    #[cfg(feature = "gpui-ui")]
                    let expected = [0., 60., 100., 340., 60.][i as usize];
                    #[cfg(feature = "gpui-ui")]
                    eprintln!(
                        "step {i} viewport {:?} bounds {:?}",
                        window.viewport_size(),
                        window.bounds()
                    );
                    #[cfg(feature = "visual-test")]
                    if i == 2 || i == 3 {
                        let frame = window.render_to_image().unwrap();
                        if let Some(dir) = std::env::var_os("WISP_CAPTURE_DIR") {
                            frame
                                .save(PathBuf::from(dir).join(format!("results-{i}.png")))
                                .unwrap();
                        }
                        let scale = window.scale_factor();
                        let y = ((expected - 28.) * scale) as u32;
                        let ink = frame
                            .enumerate_pixels()
                            .filter(|(x, py, p)| {
                                *py >= y - (8. * scale) as u32
                                    && *py <= y + (8. * scale) as u32
                                    && *x > (50. * scale) as u32
                                    && *x < (230. * scale) as u32
                                    && p.0[3] > 160
                            })
                            .count();
                        assert!(ink > 10, "missing text on last visible row");
                    }
                    #[cfg(not(feature = "gpui-ui"))]
                    self.native.check_frame(self, i);
                    #[cfg(feature = "gpui-ui")]
                    assert_eq!(window.viewport_size().height, px(expected));
                }
                match i {
                    0 => {
                        if !cfg!(feature = "visual-test")
                            && !std::env::args().any(|a| a == "--profile")
                        {
                            self.native.configure(&Settings::default());
                            assert!(self.native.has_hook());
                        }
                        self.p.disabled.push("files".into());
                        self.rates.insert("eur".into(), 1.);
                        self.rates.insert("usd".into(), 1.0704);
                        self.show(String::new())
                    }
                    1 => self.native.test_edit("100 usd"),
                    2 => {
                        assert!(self.native.visible());
                        assert!(self.rows[0].name.starts_with("93.42"));
                        assert_eq!(self.native.query(), "100 usd");
                        self.native.test_edit("apps ")
                    }
                    3 => {
                        assert_eq!(
                            self.visible().1.len(),
                            if cfg!(feature = "gpui-ui") { 7 } else { 9 }
                        );
                        self.native.test_edit("")
                    }
                    #[cfg(not(feature = "gpui-ui"))]
                    4 if !std::env::args().any(|a| a == "--profile") => {
                        assert!(self.rows.iter().all(|row| row.kind == "App"));
                        self.native.test_edit("Safari");
                    }
                    #[cfg(not(feature = "gpui-ui"))]
                    5 => {
                        self.p.disabled.retain(|d| d != "files");
                        self.event(Event::Files(
                            self.query_id,
                            vec![
                                "/tmp/Safari guide.pdf".into(),
                                "/tmp/Safari notes.txt".into(),
                            ],
                        ));
                        let file = self.rows.iter().position(|r| r.kind == "File").unwrap();
                        assert!(file > 0 && self.rows[file - 1].kind == "App");
                        self.pos = file - 1;
                        self.event(mac::motion(38, 1 << 18).unwrap());
                        assert_eq!(self.pos, file);
                    }
                    #[cfg(not(feature = "gpui-ui"))]
                    6 => {
                        self.event(mac::motion(40, 1 << 18).unwrap());
                        assert_eq!(self.rows[self.pos].kind, "App");
                        assert!(mac::motion(38, 0).is_none());
                        self.native.test_edit("");
                    }
                    _ => {
                        assert!(self.rows.iter().all(|row| row.kind == "App"));
                        self.hide();
                        assert!(!self.native.visible());
                        if std::env::args().any(|a| a == "--profile") {
                            eprintln!("WISP HIDDEN");
                            return;
                        }
                        println!("{VARIANT} UI passed");
                        std::process::exit(0)
                    }
                }
            }
            Event::Activated => {
                let path = mac::front();
                self.active.retain(|p| p != &path);
                self.active.insert(0, path);
                self.active.truncate(64);
                return;
            }
            Event::Rates(r) => {
                self.rates = r;
                save("rates.json", &self.rates);
                if !self.native.visible() {
                    return;
                }
                self.search(self.input.clone());
            }
            Event::Files(id, paths) => {
                if id != self.query_id || !self.native.visible() {
                    return;
                }
                self.files_pending = false;
                let selected = self.rows.get(self.pos).map(Row::id);
                self.files = paths
                    .iter()
                    .map(|s| {
                        Row::new(
                            Path::new(s)
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .as_ref(),
                            "File",
                            s,
                        )
                    })
                    .collect();
                self.search(self.input.clone());
                if let Some(id) = selected {
                    self.pos = self.rows.iter().position(|r| r.id() == id).unwrap_or(0)
                }
            }
            Event::Gather => {
                if !self.native.visible() {
                    return;
                }
                mac::running(|path, name| {
                    if !self.apps.iter().any(|r| r.path == path) {
                        self.apps.push(Row::new(&name, "App", &path));
                    }
                });
                self.search(self.input.clone())
            }
            Event::Hide | Event::Hot(0) if self.native.visible() => {
                self.draft = self.native.query();
                self.hide();
                return;
            }
            // Ordering out after a completed action also posts a resignation.
            Event::Hide => return,
            Event::Hot(0) => {
                let draft = std::mem::take(&mut self.draft);
                let resume = !draft.is_empty();
                self.show(draft);
                if resume {
                    self.native.select_query();
                }
            }
            Event::Hot(i) => {
                self.draft.clear();
                self.show(format!("{} ", COMMANDS[i - 1]));
            }
            Event::Edit => self.search(self.native.query()),
            Event::Move(_) if self.input.is_empty() && self.rows.is_empty() => {
                self.show("apps ".into())
            }
            Event::Move(d) => {
                self.pos = (self.pos as i32 + d).rem_euclid(self.rows.len().max(1) as i32) as usize
            }
            #[cfg(not(feature = "gpui-ui"))]
            Event::Click(i) => {
                if self.files_pending || i >= self.rows.len() {
                    return;
                }
                self.pos = i;
                self.choose(false);
            }
            Event::Choose(reveal) => self.choose(reveal),
        }
        // Keep the last complete page on screen until both sources are ready.
        // The text field is native and keeps accepting edits independently.
        #[cfg(not(feature = "gpui-ui"))]
        if self.files_pending {
            return;
        }
        #[cfg(not(feature = "gpui-ui"))]
        self.native.motion_start(self);
        self.native.layout(self.visible().1);
        #[cfg(not(feature = "gpui-ui"))]
        self.native.paint(self);
        #[cfg(feature = "gpui-ui")]
        {
            // AppKit resizes synchronously inside this window update. GPUI cannot
            // re-enter the same window to deliver the resize callback.
            if window.viewport_size() != window.bounds().size {
                window.bounds_changed(cx);
            }
            cx.notify()
        }
    }
    fn new(
        #[cfg(feature = "gpui-ui")] w: &mut Window,
        #[cfg(feature = "gpui-ui")] cx: &mut Context<Self>,
        smoke: bool,
    ) -> Self {
        let (tx, rx) = async_channel::unbounded();
        let profile = std::env::args().any(|a| a == "--profile");
        let test = profile || std::env::args().any(|s| s == "--ui-test");
        let native = mac::Native::new(
            #[cfg(feature = "gpui-ui")]
            w,
            tx.clone(),
            smoke || test,
        );
        let mut app = Self {
            active: vec![mac::front()],
            native,
            tx: tx.clone(),
            apps: scan(),
            files: vec![],
            rows: vec![],
            pos: 0,
            input: String::new(),
            draft: String::new(),
            p: if test || smoke {
                Settings::default()
            } else {
                read("settings.json")
            },
            rank: if test || smoke {
                Rank::default()
            } else {
                read("rank.json")
            },
            rates: read("rates.json"),
            file_search: None,
            query_id: 0,
            files_pending: false,
        };
        #[cfg(not(feature = "gpui-ui"))]
        mac::running(|path, name| {
            if !app.apps.iter().any(|r| r.path == path) {
                app.apps.push(Row::new(&name, "App", &path));
            }
            if !app.active.contains(&path) {
                app.active.push(path)
            }
        });
        if smoke {
            #[cfg(not(feature = "gpui-ui"))]
            {
                app.p.disabled.push("files".into());
                app.search(String::new());
                assert!(app.rows.iter().all(|row| row.kind == "App"));
                #[cfg(not(feature = "gpui-ui"))]
                app.native.motion_start(&app);
                app.native.layout(app.visible().1);
                app.native.paint(&app);
                app.native.check_frame(&app, 0);
                if std::env::var_os("WISP_CHECK_GLASS").is_some() {
                    app = mac::appkit::look::check_live(app);
                }
                app.rates.insert("eur".into(), 1.);
                app.rates.insert("usd".into(), 1.0704);
                for (i, q) in [
                    "100 usd",
                    "apps ",
                    "apps no-such-wisp-test-application",
                    "",
                    "100 + 50",
                    "10m to feet",
                    "calculator (15+5)*3",
                    "100usd to eur",
                ]
                .iter()
                .enumerate()
                {
                    app.search(q.to_string());
                    mac::appkit::set_smoke_query(&app.native, q);
                    #[cfg(not(feature = "gpui-ui"))]
                    app.native.motion_start(&app);
                    app.native.layout(app.visible().1);
                    app.native.paint(&app);
                    app.native.check_frame(&app, (10 + i) as u8);
                }
                app.search("saf".into());
                assert!(
                    app.rows
                        .iter()
                        .all(|row| matches!(row.kind, "App" | "File"))
                );
                app.search("settings ".into());
                assert!(app.rows.iter().any(|row| row.kind == "Setting"));
                let mut modes: Vec<_> = app
                    .rows
                    .iter()
                    .filter_map(|row| row.name.strip_prefix("Enable "))
                    .collect();
                modes.sort();
                assert_eq!(modes, ["apps", "calculator", "files"]);
            }
            app.search("s".into());
            #[cfg(not(feature = "gpui-ui"))]
            app.native.motion_start(&app);
            app.native.layout(app.visible().1);
            println!("{VARIANT} smoke {} {}", app.apps.len(), app.rows.len());
            std::process::exit(app.rows.is_empty() as i32)
        }
        if !test {
            let _ = fs::create_dir_all(dir());
            if !dir().join("settings.json").exists() {
                save("settings.json", &app.p)
            }
            app.p.retain_supported_modes();
            app.native.configure(&app.p);
            if std::env::args().any(|a| a == "--enable-login") {
                if !mac::logged_in() {
                    mac::login(true);
                }
                app.p.launch_at_login = mac::logged_in();
                save("settings.json", &app.p);
                eprintln!("Launch at login enabled: {}", app.p.launch_at_login);
                std::process::exit(if app.p.launch_at_login { 0 } else { 1 });
            }
        }
        if !test {
            app.configure_files();
        }
        #[cfg(not(feature = "gpui-ui"))]
        mac::appkit::forward(rx);
        #[cfg(feature = "gpui-ui")]
        cx.spawn_in(w, async move |this, cx| {
            while let Ok(e) = rx.recv().await {
                if this
                    .update_in(cx, |v, window, cx| v.event(e, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        if test {
            if profile {
                eprintln!("WISP READY");
            }
            std::thread::spawn(move || {
                for i in 0..if profile || cfg!(feature = "gpui-ui") {
                    5
                } else {
                    8
                } {
                    std::thread::sleep(Duration::from_millis(if profile && i == 0 {
                        1000
                    } else {
                        350
                    }));
                    let _ = tx.try_send(Event::Test(i));
                }
            });
            return app;
        }
        if app.p.enabled("calculator") {
            let tx = tx.clone();
            std::thread::spawn(move || {
                if let Ok(o) = Command::new("/usr/bin/curl")
                    .args([
                        "-q",
                        "-fsS",
                        "--max-time",
                        "8",
                        "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml",
                    ])
                    .output()
                {
                    let r = rates(&String::from_utf8_lossy(&o.stdout));
                    if r.len() > 1 {
                        let _ = tx.try_send(Event::Rates(r));
                    }
                }
            });
        }
        app
    }
}
#[cfg(feature = "gpui-ui")]
impl Render for Wisp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let light = self.p.appearance == "light";
        let (start, rows) = self.visible();
        let mut root = div()
            .size_full()
            .rounded(px(19.))
            .bg(rgba(
                (if light { 0xffffff00 } else { 0 }) | (self.p.tint.clamp(0., 1.) * 255.) as u32,
            ))
            .text_color(rgb(if light { 0x171719 } else { 0xfafafa }))
            .text_size(px(14.))
            .pt(px(52.))
            .px(px(8.));
        for (i, r) in rows.iter().enumerate() {
            let pos = start + i;
            let selected = pos == self.pos;
            let mut line = div()
                .id(i)
                .flex()
                .items_center()
                .h(px(40.))
                .rounded(px(10.))
                .px(px(12.))
                .gap(px(11.))
                .cursor_pointer()
                .on_click(cx.listener(move |v, _, window, cx| {
                    v.pos = pos;
                    v.event(Event::Choose(false), window, cx)
                }))
                .child(div().w(px(22.)).flex_none().child(if r.path.is_empty() {
                    if r.kind == "Copy" { "=" } else { "›" }
                } else {
                    ""
                }))
                .child(div().flex_1().truncate().child(r.name.replace('\n', " ")));
            if selected {
                line = line
                    .bg(rgba(if light { 0x00000019 } else { 0xffffff19 }))
                    .child(
                        div()
                            .text_size(px(12.))
                            .opacity(0.75)
                            .child(format!("{}  ↵", self.detail(r))),
                    )
            }
            root = root.child(line)
        }
        root
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--bench-files") {
        files::benchmark(&home());
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--bench") {
        benchmark(&std::env::args().nth(2).unwrap());
        return;
    }
    let smoke = std::env::args().any(|a| a == "--smoke");
    #[cfg(not(feature = "gpui-ui"))]
    mac::appkit::run(smoke);
    #[cfg(feature = "gpui-ui")]
    gpui_platform::application().run(move |cx| {
        cx.set_activation_policy(ActivationPolicy::Accessory);
        let bounds = Bounds::centered(None, size(px(500.), px(60.)), cx);
        cx.open_window(
            WindowOptions {
                show: false,
                focus: false,
                kind: WindowKind::PopUp,
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_background: WindowBackgroundAppearance::Blurred,
                titlebar: None,
                is_resizable: false,
                ..Default::default()
            },
            move |w, cx| cx.new(|cx| Wisp::new(w, cx, smoke)),
        )
        .unwrap();
    });
}
