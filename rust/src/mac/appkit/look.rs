use super::*;
use std::cell::Cell;
use std::time::Instant;

pub const PAD: f64 = 48.;
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Look {
    pub opacity: f64,
    pub blur: f64,
    pub smoke: f64,
    pub frost: f64,
    pub saturation: f64,
    pub grain: f64,
    pub scale: f64,
    pub edge: f64,
    pub shadow: f64,
    pub softness: f64,
    pub corners: f64,
    pub resize: f64,
    pub selection_frost: f64,
    pub selection_smoke: f64,
    pub selection_blur: f64,
    pub selection_saturation: f64,
    pub selection_edge: f64,
    pub selection_width: f64,
    pub glide: f64,
    pub rounding: f64,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            opacity: 0.,
            blur: 4.,
            smoke: 0.40,
            frost: 0.,
            saturation: 1.,
            grain: 0.04,
            scale: 0.5,
            edge: 0.04,
            shadow: 0.30,
            softness: 15.,
            corners: 10.,
            resize: 180.,
            selection_frost: 0.,
            selection_smoke: 0.20,
            selection_blur: 12.,
            selection_saturation: 1.,
            selection_edge: 0.,
            selection_width: 1.,
            glide: 130.,
            rounding: 10.,
        }
    }
}
const SELECTION_START: usize = 12;
macro_rules! controls {
 ($(($field:ident,$label:literal,$min:expr,$max:expr,$unit:literal)),*)=>{
 const CONTROLS:&[(&str,f64,f64,&str)]=&[$(($label,$min,$max,$unit)),*];
 impl Look{
 fn values(self)->[f64;CONTROLS.len()]{[$(self.$field),*]}
 fn set(&mut self,i:usize,v:f64){let fields=[$(&mut self.$field),*];*fields[i]=v.clamp(CONTROLS[i].1,CONTROLS[i].2);}
 }
 };
}
controls!(
    (opacity, "Opacity", 0., 1., "%"),
    (blur, "Blur", 0., 60., ""),
    (smoke, "Smoke", 0., 1., "%"),
    (frost, "Frost", 0., 0.6, "%"),
    (saturation, "Saturation", 0., 2.5, "×"),
    (grain, "Grain", 0., 0.25, "%"),
    (scale, "Grain size", 0.5, 3., "×"),
    (edge, "Edge light", 0., 1., "%"),
    (shadow, "Shadow", 0., 1., "%"),
    (softness, "Shadow radius", 0., 22., ""),
    (corners, "Corner radius", 0., 42., ""),
    (resize, "Window resize", 0., 500., "ms"),
    (selection_frost, "Frost", 0., 0.4, "%"),
    (selection_smoke, "Smoke", 0., 0.8, "%"),
    (selection_blur, "Blur", 0., 60., ""),
    (selection_saturation, "Saturation", 0., 2.5, "×"),
    (selection_edge, "Edge light", 0., 0.6, "%"),
    (selection_width, "Edge width", 0., 2., "pt"),
    (rounding, "Corner radius", 0., 19., ""),
    (glide, "Glide", 0., 400., "ms")
);
impl Look {
    pub(super) fn preset(&mut self, i: usize) {
        let base = Self::default();
        let previous = *self;
        if i == 5 {
            self.copy_selection(base);
            return;
        }
        *self = match i {
            0 => Self {
                opacity: 0.04,
                blur: 4.,
                smoke: 0.06,
                frost: 0.,
                grain: 0.,
                saturation: 1.3,
                edge: 0.35,
                ..base
            },
            1 => Self {
                opacity: 0.14,
                blur: 40.,
                smoke: 0.04,
                frost: 0.16,
                grain: 0.07,
                saturation: 1.5,
                edge: 0.32,
                ..base
            },
            2 => Self {
                opacity: 0.24,
                blur: 26.,
                smoke: 0.34,
                frost: 0.,
                grain: 0.025,
                saturation: 0.8,
                ..base
            },
            3 => Self {
                opacity: 0.18,
                blur: 32.,
                smoke: 0.18,
                frost: 0.06,
                scale: 1.,
                edge: 0.15,
                shadow: 0.35,
                ..base
            },
            _ => base,
        };
        if i != 4 {
            self.resize = previous.resize;
        }
        self.copy_selection(previous);
    }
    fn copy_selection(&mut self, source: Self) {
        for (i, v) in source
            .values()
            .into_iter()
            .enumerate()
            .skip(SELECTION_START)
        {
            self.set(i, v);
        }
    }
}
#[derive(Clone, Copy)]
struct Tween {
    from: f64,
    to: f64,
    start: Instant,
    ms: f64,
}
impl Tween {
    fn new(x: f64) -> Self {
        Self {
            from: x,
            to: x,
            start: Instant::now(),
            ms: 0.,
        }
    }
    fn at(self, now: Instant) -> f64 {
        if self.ms <= 0. {
            return self.to;
        }
        let t = (now.saturating_duration_since(self.start).as_secs_f64() * 1000. / self.ms).min(1.);
        if t >= 1. {
            return self.to;
        }
        self.to + (self.from - self.to) * (1. - t).powi(3)
    }
    fn aim(&mut self, x: f64, ms: f64, now: Instant) {
        if ms == 0. {
            *self = Self::new(x)
        } else if self.to != x {
            *self = Self {
                from: self.at(now),
                to: x,
                start: now,
                ms,
            };
        }
    }
}
pub struct Motion {
    height: Cell<Tween>,
    preview_fade: Cell<Tween>,
    scroll: Cell<Tween>,
    page: Cell<(u64, usize)>,
    crossing: Cell<i8>,
    top: Cell<Tween>,
    size: Cell<Tween>,
    link: Cell<Id>,
    settle: Cell<u8>,
    pub glass: Id,
    pub grain: Id,
    pub smoke: Id,
    shadow: Id,
    pub opacity: Id,
    light: Cell<bool>,
    pub last: Cell<Option<Look>>,
    pub editor: RefCell<Option<Editor>>,
}
impl Motion {
    pub(super) fn returning(&self) -> bool {
        self.crossing.get() < 0
    }
    pub fn new(content: Id) -> Self {
        unsafe {
            let glass = obj![
                obj![obj![obj![content, window], contentView], subviews],
                firstObject
            ];
            // Isolate the shadow so its solid interior never tints the backdrop.
            let root = obj![obj![content, window], contentView];
            let shadow = obj![class!(NSView), new];
            call![shadow,setWantsLayer:Bool::YES];
            call![root,addSubview:shadow,positioned:-1isize,relativeTo:glass];
            call![shadow, release];
            let mask = obj![class!(CAShapeLayer), layer];
            call![mask,setFillRule:&*ns("even-odd")];
            call![obj![shadow,layer],setMask:mask];
            let opacity = surface(content, 0.);
            let smoke = surface(content, 0.);
            let grain = surface(content, 0.);
            for v in [opacity, smoke, grain] {
                call![v,setAutoresizingMask:18usize];
            }
            Self {
                height: Cell::new(Tween::new(MAX_HEIGHT)),
                preview_fade: Cell::new(Tween::new(0.)),
                scroll: Cell::new(Tween::new(0.)),
                page: Cell::new((0, 0)),
                crossing: Cell::new(0),
                top: Cell::new(Tween::new(90.)),
                size: Cell::new(Tween::new(38.)),
                link: Cell::new(nil()),
                settle: Cell::new(0),
                glass,
                smoke,
                shadow,
                opacity,
                grain,
                light: Cell::new(false),
                last: Cell::new(None),
                editor: RefCell::new(None),
            }
        }
    }
}
pub fn check_live(app: Wisp, events: &async_channel::Receiver<Event>) -> Wisp {
    STATE.with(|slot| {
        let screen: NSRect = unsafe { msg_send![obj![class!(NSScreen), mainScreen], visibleFrame] };
        let left = app.native.show_controls(app.p.look, screen);
        let (panel, slider,tabs,selection_slider,pages) = {
            let slot = app.native.results.motion.editor.borrow();
            let editor = slot.as_ref().unwrap();
            (editor.panel, editor.controls[1].0,editor.tabs,editor.controls[SELECTION_START].0,editor.pages)
        };
        unsafe {
            let frame: NSRect = msg_send![panel, frame];
            let visible: Bool = msg_send![panel, isVisible];
            let can_key: Bool = msg_send![panel, canBecomeKeyWindow];
            assert!(visible.as_bool() && !can_key.as_bool());
            assert!(
                frame.origin.x >= left + PAD + WIDTH
                    && frame.origin.x + frame.size.width <= screen.origin.x + screen.size.width
            );
            app.native.dismiss_editor();
            let visible: Bool = msg_send![panel, isVisible];
            assert!(!visible.as_bool());
        }
        slot.replace(Some(app));
        unsafe {
            for i in [0isize,1] {
                call![tabs,setSelectedSegment:i];
                let sent:Bool=msg_send![tabs,sendAction:sel!(changePage:),to:obj![tabs,target]];
                assert!(sent.as_bool());
                for (idx,page) in pages.iter().enumerate(){
                    let hidden:Bool=msg_send![*page,isHidden];
                    assert_eq!(hidden.as_bool(),idx!=i as usize);
                }
            }
            call![selection_slider,setDoubleValue:0.21f64];
            let sent:Bool=msg_send![selection_slider,sendAction:sel!(adjust:),to:obj![selection_slider,target]];
            assert!(sent.as_bool());
            assert_eq!(slot.borrow().as_ref().unwrap().p.look.selection_frost,0.21);
            call![slider,setDoubleValue:37f64];
            let sent: Bool = msg_send![slider,sendAction:sel!(adjust:),to:obj![slider,target]];
            assert!(sent.as_bool());
        }
        assert_eq!(slot.borrow().as_ref().unwrap().p.look.blur, 37.);
        slot.borrow().as_ref().unwrap().native.check_glass();
        let mut app = slot.take().unwrap();
        check_search_resize(&mut app,events);
        app
    })
}
// Keep worker replies queued so the intermediate layout is observable.
fn check_search_resize(app: &mut Wisp, events: &async_channel::Receiver<Event>) {
    let root = std::env::temp_dir().join(format!("wisp-resize-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for i in 0..5 {
        fs::write(root.join(format!("receipt-{i}")), "").unwrap();
    }
    let (tx, rx) = async_channel::unbounded();
    app.file_search = Some(files::Service::start(root.clone(), tx));
    app.p.disabled.retain(|d| d != "files");
    unsafe {
        call![app.native.panel,orderBack:nil::<Obj>()];
    }
    let edit = |app: &mut Wisp, text: &str| {
        unsafe {
            call![app.native.field,setStringValue:&*ns(text)];
        }
        app.event(Event::Edit);
    };
    let reply = || {
        let start = Instant::now();
        loop {
            if let Ok(e) = rx.try_recv() {
                return e;
            }
            assert!(start.elapsed() < std::time::Duration::from_secs(3));
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    edit(app, "files rec");
    app.event(reply());
    let full = app.native.height();
    assert_eq!(app.files.len(), 5);
    assert!(full > 100.);
    let first = string(unsafe { obj![app.native.results.lines[0].title, stringValue] });
    edit(app, "files rece");
    let late = reply();
    edit(app, "files recex");
    let empty = reply();
    edit(app, "files rece");
    app.event(late);
    app.event(empty);
    assert!(app.files_pending && app.files.is_empty());
    assert_eq!(app.native.height(), full);
    let title = app.native.results.lines[0].title;
    assert_eq!(string(unsafe { obj![title, stringValue] }), first);
    let title_hidden: Bool = unsafe { msg_send![title, isHidden] };
    assert!(!title_hidden.as_bool());
    let hidden: Bool = unsafe { msg_send![app.native.results.empty, isHidden] };
    assert!(hidden.as_bool());
    app.event(reply());
    assert!(!app.files_pending);
    assert_eq!(app.files.len(), 5);
    assert_eq!(app.native.height(), full);
    edit(app, "files absent");
    assert_eq!(app.native.height(), full);
    app.event(reply());
    assert_eq!(app.native.height(), TOP);
    edit(app, "files rec");
    let stale = reply();
    edit(app, "100 + 2");
    app.event(stale);
    assert!(!app.files_pending && app.files.is_empty());
    assert_eq!(app.rows[0].name, "102");
    // Dismissal retains the query, even if a search was in flight.
    unsafe {
        call![app.native.panel,setAlphaValue:0f64];
    }
    edit(app, "files rec");
    let cancelled = reply();
    app.event(Event::Hide);
    assert_eq!(app.draft, "files rec");
    app.event(Event::Hot(0));
    assert_eq!(app.native.query(), "files rec");
    app.event(cancelled);
    assert!(app.files_pending);
    app.event(reply());
    assert_eq!(app.files.len(), 5);
    edit(app, "10m to feet");
    app.event(Event::Hot(0));
    app.event(Event::Hot(0));
    assert_eq!(app.native.query(), "10m to feet");
    assert_eq!(app.rows[0].name, "32.80839895 ft");
    assert!(app.draft.is_empty());
    unsafe {
        let editor = obj![app.native.field, currentEditor];
        assert!(!editor.is_null());
        let range: NSRange = msg_send![editor, selectedRange];
        assert_eq!(range, NSRange::new(0, 11));
        call![app.native.panel,setAlphaValue:1f64];
        call![app.native.panel,setFrameTopLeftPoint:NSPoint::new(-9000.,-9000.)];
    }
    println!("Draft recall, selection and cancelled file query passed");
    check_scroll(app, events);
    app.hide();
    app.p.disabled.push("files".into());
    app.configure_files();
    fs::remove_dir_all(root).unwrap();
    println!("Pending file search, late replies and final resize passed");
}
fn check_scroll(app: &mut Wisp, events: &async_channel::Receiver<Event>) {
    app.rows = vec![Row::new("One", "App", "/Applications/One.app")];
    app.rows
        .extend((0..14).map(|i| Row::new(&format!("File {i}"), "File", &format!("/tmp/{i}"))));
    app.query_id += 1;
    let render = |app: &mut Wisp, pos, animate| {
        app.pos = pos;
        app.native.transition(app, animate);
        app.native.layout(app.visible().1);
        app.native.paint(app);
    };
    let offset = |n: &Native| unsafe {
        let bounds: NSRect = msg_send![n.results.body, bounds];
        bounds.origin.y
    };
    let advance = |n: &Native, ms| {
        let m = &n.results.motion;
        for cell in [&m.height, &m.preview_fade, &m.scroll, &m.top] {
            let mut t = cell.get();
            t.start -= std::time::Duration::from_millis(ms);
            cell.set(t);
        }
        n.step();
    };
    render(app, 8, false);
    let hover = |app: &mut Wisp, slot: usize, dy: f64| unsafe {
        let n = &app.native;
        let hit: NSRect = msg_send![n.results.lines[slot].hit, frame];
        let point: NSPoint = msg_send![n.results.body,convertPoint:NSPoint::new(100.,hit.origin.y+dy),toView:nil::<Obj>()];
        let number: isize = msg_send![n.panel, windowNumber];
        let mouse = obj![class!(NSEvent),mouseEventWithType:5usize,location:point,modifierFlags:0usize,timestamp:1f64,windowNumber:number,context:nil::<Obj>(),eventNumber:0isize,clickCount:0isize,pressure:0f32];
        call![obj![class!(NSApplication),sharedApplication],sendEvent:mouse];
        let e = std::iter::from_fn(|| events.try_recv().ok())
            .find(|e| matches!(e, Event::Hover(..)))
            .expect("panel missed mouse move");
        app.event(e);
    };
    hover(app, 3, ROW / 2.);
    assert_eq!(app.pos, 3);
    hover(app, 1, ROW + HEADER / 2.);
    assert_eq!(app.pos, 3);
    app.event(Event::Move(-1));
    assert_eq!(app.pos, 2);
    hover(app, 8, ROW / 2.);
    assert_eq!(app.pos, 8);
    let full = app.native.height();
    render(app, 9, true);
    assert!(offset(&app.native) > 0.);
    advance(&app.native, 45);
    assert!((0.1..ROW + HEADER).contains(&offset(&app.native)));
    let fade_width = |n: &Native| unsafe {
        let mask = n.results.fade;
        let frame: NSRect = msg_send![mask, frame];
        let locations = obj![mask, locations];
        let lower: f64 = msg_send![obj![locations,objectAtIndex:1usize], doubleValue];
        let upper: f64 = msg_send![obj![locations,objectAtIndex:2usize], doubleValue];
        let clear: f64 = msg_send![obj![locations,objectAtIndex:6usize], doubleValue];
        let top = (1. - upper) * frame.size.height;
        if offset(n).abs() > 10. {
            assert!(top > 30.);
            assert!((1. - clear) * frame.size.height > 6.);
            assert!(lower * frame.size.height <= 8. + HEADER + 0.01);
        } else if offset(n) == 0. {
            assert!(top <= 8.01);
        }
        assert!(
            (frame.origin.y + frame.size.height - offset(n) - MAX_HEIGHT + TOP + HEADER).abs()
                < 0.01,
            "mask {:?} offset {} height {}",
            frame,
            offset(n),
            n.height()
        );
        lower * frame.size.height
    };
    assert!(fade_width(&app.native) > 10.);
    assert_eq!(app.native.height(), full);
    // Reversing the selection during a scroll must not reverse the list.
    render(app, 8, true);
    assert_eq!(app.visible().0, 1);
    advance(&app.native, 300);
    for pos in (1..8).rev() {
        render(app, pos, true);
        assert_eq!(app.visible().0, 1);
        assert_eq!(offset(&app.native), 0.);
    }
    render(app, 0, true);
    assert_eq!(app.visible().0, 0);
    assert!(offset(&app.native) < 0.);
    advance(&app.native, 45);
    render(app, 8, true);
    let before = offset(&app.native);
    render(app, 9, true);
    assert!((offset(&app.native) - ROW - HEADER - before).abs() < 6.);
    advance(&app.native, 300);
    assert_eq!(app.native.height(), full);
    assert_eq!(offset(&app.native), 0.);

    let mask: NSRect = unsafe { msg_send![app.native.results.fade, frame] };
    assert_eq!(mask.size.height, full - TOP - HEADER);
    let next = &app.native.results.lines[10];
    unsafe {
        let hit: NSRect = msg_send![next.hit, frame];
        let hidden: Bool = msg_send![next.hit, isHidden];
        let index: isize = msg_send![next.hit, tag];
        assert!(!hidden.as_bool());
        assert_eq!(index, 10);
        assert!(
            hit.origin.y >= mask.origin.y && hit.origin.y < mask.origin.y + fade_width(&app.native)
        );
        assert_eq!(string(obj![next.title, stringValue]), "File 9");
    }
    if let Some(dir) = std::env::var_os("WISP_PIXEL_DIR") {
        let path = PathBuf::from(dir);
        super::pixels::scroll_frame(&app.native, path.clone());
        fs::rename(path.join("scroll.png"), path.join("preview-row.png")).unwrap();
    }
    render(app, 10, true);
    advance(&app.native, 30);
    fade_width(&app.native);
    assert!((0.1..ROW).contains(&offset(&app.native)));
    if let Some(dir) = std::env::var_os("WISP_PIXEL_DIR") {
        super::pixels::scroll_frame(&app.native, dir.into());
    }
    advance(&app.native, 300);
    assert_eq!(offset(&app.native), 0.);
    assert_eq!(
        string(unsafe { obj![app.native.results.lines[8].title, stringValue] }),
        "File 9"
    );
    assert!(fade_width(&app.native) > ROW / 2.);
    render(app, 14, false);
    for pos in (6..14).rev() {
        render(app, pos, true);
        assert_eq!(app.visible().0, 6);
        assert_eq!(offset(&app.native), 0.);
    }
    assert_eq!(app.native.height(), full);
    assert!(fade_width(&app.native) <= 8.01);
    hover(app, 3, ROW / 2.);
    assert_eq!(app.pos, 9);
    assert_eq!(app.visible().0, 6);
    println!(
        "Mouse hover, keyboard handoff, scrolling, reversal, edge fades and section height passed"
    );
}
extern "C" fn tick(_: &Obj, _: Sel, _: Id) {
    STATE.with(|slot| {
        if let Ok(state) = slot.try_borrow()
            && let Some(app) = state.as_ref()
        {
            app.native.step();
        }
    });
}
impl Native {
    pub fn page_start(&self, query_id: u64) -> usize {
        let (query, start) = self.results.motion.page.get();
        if query == query_id { start } else { 0 }
    }
    pub fn motion_start(&self, app: &Wisp) {
        unsafe {
            let reduce: Bool = msg_send![ws(), accessibilityDisplayShouldReduceMotion];
            let animate = self.visible()
                && !reduce.as_bool()
                && !std::env::args()
                    .any(|a| matches!(a.as_str(), "--ui-test" | "--profile" | "--smoke"));
            self.transition(app, animate);
        }
    }
    fn transition(&self, app: &Wisp, animate: bool) {
        let (start, rows) = app.visible();
        let pos = app.pos - start;
        let look = app.p.look;
        unsafe {
            let m = &self.results.motion;
            let now = Instant::now();
            let aim = |cell: &Cell<Tween>, x, ms| {
                let mut t = cell.get();
                t.aim(x, if animate { ms } else { 0. }, now);
                cell.set(t);
            };
            let (query, prev) = m.page.replace((app.query_id, start));
            let adjacent = animate
                && query == app.query_id
                && prev.abs_diff(start) == 1
                && prev < app.rows.len()
                && start < app.rows.len();
            let boundary = adjacent && app.rows[prev].kind != app.rows[start].kind;
            let duration = if boundary {
                look.resize.clamp(0., 500.)
            } else {
                look.glide.clamp(0., 400.)
            };
            if adjacent && duration > 0. {
                let distance = ROW + if boundary { HEADER } else { 0. };
                let offset =
                    m.scroll.get().at(now) + if start > prev { distance } else { -distance };
                m.scroll.set(Tween {
                    from: offset.clamp(-distance, distance),
                    to: 0.,
                    start: now,
                    ms: duration,
                });
                m.crossing.set(if !boundary {
                    0
                } else if start > prev {
                    1
                } else {
                    -1
                });
            } else if prev != start || query != app.query_id || !animate {
                m.scroll.set(Tween::new(0.));
                m.crossing.set(0);
            }
            // Use the space freed by the heading for a faded preview of the next row.
            let resize = look.resize.clamp(0., 500.);
            let list = panel_height(rows);
            let window = panel_height(&app.rows).max(list);
            aim(&m.height, window, resize);
            let extra = if start + rows.len() < app.rows.len() {
                window - list
            } else {
                0.
            };
            aim(&m.preview_fade, extra, resize);
            if let Some((_, y, h)) = slots(rows, MAX_HEIGHT).nth(pos) {
                let hidden: Bool = msg_send![self.results.highlight, isHidden];
                let speed = if hidden.as_bool() { 0. } else { duration };
                aim(&m.top, MAX_HEIGHT - y - h, speed);
                aim(&m.size, h, speed);
            }
            if m.link.get().is_null() {
                let mut cls = ClassBuilder::new(c"WispAnimator", class!(NSObject)).unwrap();
                cls.add_method(sel!(tick:), tick as extern "C" fn(_, _, _));
                let target = obj![cls.register(), new];
                let link = obj![obj![class!(NSScreen),mainScreen],displayLinkWithTarget:target,selector:sel!(tick:)];
                call![link,addToRunLoop:obj![class!(NSRunLoop),mainRunLoop],forMode:NSRunLoopCommonModes];
                m.link.set(link);
            }
            m.settle.set(4);
            call![m.link.get(),setPaused:Bool::NO];
            self.step();
        }
    }
    pub fn height(&self) -> f64 {
        unsafe {
            let f: NSRect = msg_send![self.panel, frame];
            f.size.height - 2. * PAD
        }
    }
    pub(super) fn test_glide(&self, top: f64) {
        let m = &self.results.motion;
        let mut t = m.top.get();
        t.aim(top, Look::default().glide, Instant::now());
        m.top.set(t);
        m.settle.set(4);
        unsafe {
            call![m.link.get(),setPaused:Bool::NO];
        }
    }
    fn scroll_edges(&self, height: f64, scroll: f64, preview: f64) {
        // Fade only the row content. At rest the ramps fit inside the row
        // padding, leaving the first and last labels at full contrast.
        let visible = (height - TOP - HEADER).max(1.);
        let distance = if self.results.motion.crossing.get() == 0 {
            ROW
        } else {
            ROW + HEADER
        };
        let travel = scroll.abs().min((distance - scroll.abs()).max(0.));
        let width = 8. + travel.min(16.).max(preview);
        let bottom = (width / visible).min(0.5);
        // Hide the trailing sliver of a glyph before it reaches the clip.
        // Ease the longer upper ramp back into the padding as the row settles.
        let t = (travel / 12.).min(1.);
        let strength = t * t * (3. - 2. * t);
        let top = ((8. + 30. * strength) / visible).min(0.5);
        let clear = ((1. + 7. * strength) / visible).min(top);
        let ramp = top - clear;
        let fade = self.results.fade;
        unsafe {
            let stops = obj![class!(NSMutableArray), array];
            for v in [
                0.,
                bottom,
                1. - top,
                1. - top + 0.25 * ramp,
                1. - top + 0.5 * ramp,
                1. - top + 0.75 * ramp,
                1. - clear,
                1.,
            ] {
                call![stops,addObject:obj![class!(NSNumber),numberWithDouble:v]];
            }
            call![class!(CATransaction), begin];
            call![class!(CATransaction),setDisableActions:Bool::YES];
            call![fade,setFrame:rect(0.,MAX_HEIGHT-height+scroll,WIDTH,visible)];
            call![fade,setLocations:stops];
            call![class!(CATransaction), commit];
        }
    }
    fn step(&self) {
        unsafe {
            let m = &self.results.motion;
            let now = Instant::now();
            let h = m.height.get().at(now);
            let preview = m.preview_fade.get().at(now);
            let top = m.top.get().at(now);
            let size = m.size.get().at(now);
            let scroll = m.scroll.get().at(now);

            call![self.results.body,setBoundsOrigin:NSPoint::new(0.,scroll)];

            let active = scroll != 0.
                || preview != m.preview_fade.get().to
                || h != m.height.get().to
                || top != m.top.get().to
                || size != m.size.get().to;
            let mut f: NSRect = msg_send![self.panel, frame];
            let mut height = (h * 2.).round() / 2.;
            if self.height() != height {
                f.origin.y += self.height() - height;
                f.size.height = height + 2. * PAD;
                call![self.panel,setFrame:f,display:Bool::NO];
                height = self.height();
                call![obj![self.panel, contentView], layoutSubtreeIfNeeded];
                call![m.glass, layoutSubtreeIfNeeded];
                call![obj![self.field,superview],setFrame:rect(0.,0.,WIDTH,height)];
            }
            // Carry the Files heading through the clip edge without drawing it twice.
            let (primary, secondary, alpha, old_alpha) = match m.crossing.get() {
                1 => (scroll, 0., 1., scroll / (ROW + HEADER)),
                -1 => (0., ROW + HEADER + scroll, 1. + scroll / (ROW + HEADER), 1.),
                _ => (0., 0., 1., 0.),
            };
            for (label, offset, opacity) in [
                (self.results.section, primary, alpha),
                (self.results.departing, secondary, old_alpha),
            ] {
                call![label,setFrame:rect(19.,height-TOP-HEADER+4.-offset,300.,18.)];
                call![label,setAlphaValue:opacity];
            }
            // Resizing glass rebuilds its material. Translate it at a constant
            // size between normal rows, resizing only for the conversion card.
            let selection = self.results.highlight;
            let old: NSRect = msg_send![selection, frame];
            if old.size.height == size {
                call![selection,setFrameOrigin:NSPoint::new(8.,height-top-size)];
            } else {
                call![selection,setFrame:rect(8.,height-top-size,WIDTH-16.,size)];
                call![selection, layoutSubtreeIfNeeded];
            }
            self.scroll_edges(height, scroll, preview);
            if let Some(p) = m.last.get() {
                self.finish_glass(p);
            }
            if !active {
                m.settle.set(m.settle.get().saturating_sub(1));
                if m.settle.get() == 0 {
                    call![m.link.get(),setPaused:Bool::YES];
                }
            }
        }
    }
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPathCreateWithRoundedRect(r: NSRect, x: f64, y: f64, t: *const c_void) -> *const c_void;
    static NSRunLoopCommonModes: Id;
    fn CGPathCreateMutable() -> *mut c_void;
    fn CGPathAddRect(path: *mut c_void, t: *const c_void, r: NSRect);
    fn CGPathAddPath(path: *mut c_void, t: *const c_void, other: *const c_void);
    fn CGPathRelease(path: *const c_void);
}
fn texture(view: Id, scale: f64) {
    unsafe {
        let w = (WIDTH * 2. / scale).ceil() as isize;
        let h = (MAX_HEIGHT * 2. / scale).ceil() as isize;
        let rep = obj![obj![class!(NSBitmapImageRep),alloc],initWithBitmapDataPlanes:nil::<*mut u8>(),pixelsWide:w,pixelsHigh:h,bitsPerSample:8isize,samplesPerPixel:1isize,hasAlpha:Bool::NO,isPlanar:Bool::NO,colorSpaceName:&*ns("NSCalibratedWhiteColorSpace"),bytesPerRow:w,bitsPerPixel:8isize];
        if rep.is_null() {
            return;
        }
        let ptr: *mut u8 = msg_send![rep, bitmapData];
        let mut seed = 17u32;
        for b in std::slice::from_raw_parts_mut(ptr, (w * h) as usize) {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            *b = seed as u8;
        }
        let image: *const c_void = msg_send![rep, CGImage];
        call![obj![view,layer],setContents:image.cast_mut().cast::<Obj>()];
        call![rep, release];
    }
}
// Inspect only the outer glass material. Never change nested selection filters.
fn tune(layer: Id, content: Id, p: Look, verify: bool) -> bool {
    if layer.is_null() || layer == content {
        return false;
    }
    unsafe {
        let filters = obj![layer, filters];
        let mut found = false;
        each(filters, |f| {
            if string(obj![f, description]) != "glassBackground" {
                return;
            }
            let ok: Bool = msg_send![f,respondsToSelector:sel!(inputKeys)];
            if !ok.as_bool() {
                return;
            }
            let keys = obj![f, inputKeys];
            // Core Animation compares the old and new filter objects. Mutating
            // the installed object in place leaves the render server unchanged.
            let mut replacement: Id = nil();
            for (key, value) in [
                ("inputBlurRadius", p.blur),
                ("inputBlurFillBlurRadius", p.blur),
                ("inputFaceColorMatrixSaturation", p.saturation),
                ("inputFaceOpacity", 1.),
                ("inputFaceColorMatrixWhite", 1.),
                ("inputFaceColorMatrixBlack", 0.),
                ("inputFaceColorMatrixMaxLuma", 1.),
                ("inputFaceColorMatrixMaxLumaSDR", 1.),
            ] {
                let key = ns(key);
                let has: Bool = msg_send![keys,containsObject:&*key];
                if !has.as_bool() {
                    continue;
                }
                let old: f64 = msg_send![obj![f,valueForKey:&*key], doubleValue];
                if (old - value).abs() > 0.001 {
                    assert!(!verify, "{} reset to {old} from {value}", key);
                    if replacement.is_null() {
                        replacement = obj![f, copy];
                    }
                    call![replacement,setValue:obj![class!(NSNumber),numberWithDouble:value],forKey:&*key];
                }
                found = true;
            }
            if !replacement.is_null() {
                let next = obj![filters, mutableCopy];
                let index: usize = msg_send![filters,indexOfObjectIdenticalTo:f];
                call![next,replaceObjectAtIndex:index,withObject:replacement];
                call![layer,setFilters:next];
                call![next, release];
                call![replacement, release];
            }
        });
        if !found {
            each(obj![layer, sublayers], |l| {
                if !found {
                    found = tune(l, content, p, verify)
                }
            });
        }
        found
    }
}
impl Native {
    fn finish_glass(&self, p: Look) {
        unsafe {
            let m = &self.results.motion;
            let layer = obj![m.glass, layer];
            let host = obj![obj![self.field, superview], layer];
            tune(layer, host, p, false);
            let r = &self.results;
            let face = obj![r.selection_face, layer];
            let selection = Look {
                blur: p.selection_blur,
                saturation: p.selection_saturation,
                ..p
            };
            tune(obj![r.highlight, layer], face, selection, false);
            let root = obj![m.shadow, layer];
            let path = CGPathCreateWithRoundedRect(
                rect(PAD, PAD, WIDTH, self.height()),
                p.corners,
                p.corners,
                std::ptr::null(),
            );
            let frame = rect(0., 0., WIDTH + PAD * 2., self.height() + PAD * 2.);
            call![m.shadow,setFrame:frame];
            call![root,setShadowPath:path];
            let mask = obj![root, mask];
            let cutout = CGPathCreateMutable();
            CGPathAddRect(cutout, std::ptr::null(), frame);
            CGPathAddPath(cutout, std::ptr::null(), path);
            call![mask,setFrame:frame];
            call![mask,setPath:cutout.cast_const()];
            CGPathRelease(cutout);
            CGPathRelease(path);
        }
    }
    pub fn style(&self, mut p: Look) {
        unsafe {
            for (i, v) in p.values().into_iter().enumerate() {
                p.set(i, v)
            }
            let r = &self.results;
            let m = &r.motion;
            let old = m.last.replace(Some(p));
            let light =
                string(obj![obj![self.panel, effectiveAppearance], name]) == "NSAppearanceNameAqua";
            if m.light.replace(light) == light && old == Some(p) {
                return;
            }
            let host = obj![self.field, superview];
            let layer = obj![host, layer];
            let root = obj![m.shadow, layer];
            call![root,setShadowOpacity:p.shadow as f32];
            call![root,setShadowRadius:p.softness];
            call![root,setShadowOffset:NSSize::new(0.,-5.)];
            call![layer,setCornerRadius:p.corners];
            if objc2::runtime::AnyClass::get(c"NSGlassEffectView").is_some() {
                call![m.glass,setCornerRadius:p.corners];
                call![r.highlight,setCornerRadius:p.rounding];
            } else {
                call![obj![m.glass,layer],setCornerRadius:p.corners];
                call![obj![r.highlight,layer],setCornerRadius:p.rounding];
                fill(r.highlight, 1., 0.15);
            }
            // A soft contrasting veil and a thin rim keep the glass visible
            // against both dark wallpaper and bright windows.
            let tone = if light { 0f64 } else { 1f64 };
            // Composite the frost above smoke without dimming the row content.
            let alpha = p.selection_frost + (1. - p.selection_frost) * p.selection_smoke;
            let white = p.selection_frost / alpha.max(f64::EPSILON);
            fill(
                r.selection_face,
                if light { 1. - white } else { white },
                alpha,
            );
            let face = obj![r.selection_face, layer];
            let rim: *const c_void = msg_send![
                obj![class!(NSColor),colorWithWhite:tone,alpha:p.selection_edge],
                CGColor
            ];
            call![face,setCornerRadius:p.rounding];
            call![face,setBorderWidth:p.selection_width];
            call![face,setBorderColor:rim];
            let border: *const c_void = msg_send![
                obj![class!(NSColor),colorWithWhite:1f64,alpha:p.edge],
                CGColor
            ];
            call![layer,setBorderColor:border];
            call![layer,setBorderWidth:0.75f64];
            let bounds: NSRect = msg_send![host, bounds];
            for view in [m.opacity, m.smoke, r.tint] {
                call![view,setFrame:bounds];
            }
            fill(m.opacity, if light { 0.94 } else { 0.10 }, p.opacity);
            fill(m.smoke, 0., p.smoke);
            fill(r.tint, 1., p.frost);
            call![m.grain,setFrame:rect(0.,bounds.size.height-MAX_HEIGHT,WIDTH,MAX_HEIGHT)];
            call![m.grain,setAutoresizingMask:8usize];
            if old.is_none_or(|o| o.scale != p.scale) {
                texture(m.grain, p.scale);
            }
            call![m.grain,setAlphaValue:p.grain];
            self.finish_glass(p);
        }
    }
}
const PAGE_HEIGHT: [f64; 2] = [540., 354.];
pub struct Editor {
    tabs: Id,
    pages: [Id; 2],
    panel: Id,
    controls: Vec<(Id, Id)>,
}
extern "C" fn adjust(_: &Obj, _: Sel, sender: Id) {
    unsafe {
        let tag: isize = msg_send![sender, tag];
        let value = if tag >= 0 {
            msg_send![sender, doubleValue]
        } else {
            0.
        };
        STATE.with(|slot| {
            let mut state = slot.borrow_mut();
            let Some(app) = state.as_mut() else { return };
            if tag < 0 {
                app.p.look.preset((-tag - 1) as usize)
            } else {
                app.p.look.set(tag as usize, value)
            }
            app.native.style(app.p.look);
            let motion = &app.native.results.motion;
            motion.settle.set(4);
            call![motion.link.get(),setPaused:Bool::NO];
            if let Some(editor) = app.native.results.motion.editor.borrow().as_ref() {
                editor.sync(app.p.look);
            }
            if !std::env::args().any(|a| a == "--smoke") {
                save("settings.json", &app.p);
            }
        });
    }
}
extern "C" fn change_page(_: &Obj, _: Sel, sender: Id) {
    let idx: isize = unsafe { msg_send![sender, selectedSegment] };
    if !(0..2).contains(&idx) {
        return;
    }
    STATE.with(|slot| {
        if let Some(app) = slot.borrow().as_ref()
            && let Some(editor) = app.native.results.motion.editor.borrow().as_ref()
        {
            editor.select(idx as usize);
        }
    });
}
extern "C" fn keep_search_focus(_: &Obj, _: Sel) -> Bool {
    Bool::NO
}
impl Editor {
    fn select(&self, idx: usize) {
        unsafe {
            let h = PAGE_HEIGHT[idx];
            let before: NSRect = msg_send![self.panel, frame];
            call![self.panel,setContentSize:NSSize::new(362.,h+46.)];
            call![self.panel,setFrameTopLeftPoint:NSPoint::new(before.origin.x,before.origin.y+before.size.height)];
            call![self.tabs,setSelectedSegment:idx as isize];
            call![self.tabs,setFrame:rect(16.,h+6.,330.,30.)];
            for (i, page) in self.pages.iter().enumerate() {
                call![*page,setHidden:Bool::from(i!=idx)];
            }
        }
    }
    fn new() -> Self {
        unsafe {
            let mut panel_class = ClassBuilder::new(c"WispControls", class!(NSPanel)).unwrap();
            panel_class.add_method(
                sel!(canBecomeKeyWindow),
                keep_search_focus as extern "C" fn(_, _) -> Bool,
            );
            let panel = obj![obj![panel_class.register(),alloc],initWithContentRect:rect(0.,0.,362.,598.),styleMask:129usize,backing:2usize,defer:Bool::NO];
            call![panel,setTitle:&*ns("Wisp Appearance")];
            call![panel,setLevel:102isize];
            call![panel,setCollectionBehavior:257usize];
            call![panel,setReleasedWhenClosed:Bool::NO];
            call![panel,setHidesOnDeactivate:Bool::NO];
            call![panel,setBecomesKeyOnlyIfNeeded:Bool::YES];
            let host = obj![panel, contentView];
            let mut cls = ClassBuilder::new(c"WispStyleTarget", class!(NSObject)).unwrap();
            cls.add_method(sel!(adjust:), adjust as extern "C" fn(_, _, _));
            cls.add_method(sel!(changePage:), change_page as extern "C" fn(_, _, _));
            let target = obj![cls.register(), new];
            let tabs = obj![class!(NSSegmentedControl), new];
            call![tabs,setSegmentCount:2isize];
            call![tabs,setTarget:target];
            call![tabs,setAction:sel!(changePage:)];
            for (i, name) in ["Background", "Selection"].iter().enumerate() {
                call![tabs,setLabel:&*ns(name),forSegment:i as isize];
                call![tabs,setWidth:159f64,forSegment:i as isize];
            }
            call![host,addSubview:tabs];
            call![tabs, release];
            let pages = PAGE_HEIGHT.map(|h| {
                let view = obj![obj![class!(NSView),alloc],initWithFrame:rect(0.,0.,362.,h)];
                call![host,addSubview:view];
                call![view, release];
                view
            });
            for (i, (text, x, w)) in [
                ("Clear", 13., 70.),
                ("Frosted", 83., 80.),
                ("Smoked", 163., 85.),
                ("Smoked Frost", 248., 105.),
                ("Reset", 262., 90.),
                ("Reset selection", 218., 134.),
            ]
            .into_iter()
            .enumerate()
            {
                let b = obj![class!(NSButton),buttonWithTitle:&*ns(text),target:target,action:sel!(adjust:)];
                call![b,setControlSize:1isize];
                call![b,setTag:-(i as isize)-1];
                call![b,setFrame:rect(x,if i>=4{9.}else{502.},w,30.)];
                call![pages[usize::from(i==5)],addSubview:b];
            }
            let mut controls = vec![];
            let mut y = 499.;
            for (i, &(name, min, max, _)) in CONTROLS.iter().enumerate() {
                let host = pages[usize::from(i >= SELECTION_START)];
                if i == SELECTION_START {
                    y = PAGE_HEIGHT[1];
                }
                if let Some(group) = match i {
                    0 => Some("Glass"),
                    5 => Some("Surface"),
                    11 => Some("Motion"),
                    SELECTION_START => Some("Glass"),
                    16 => Some("Edge & motion"),
                    _ => None,
                } {
                    y -= 28.;
                    let t = label(host, 12.);
                    call![t,setFont:obj![class!(NSFont),boldSystemFontOfSize:12f64]];
                    call![t,setStringValue:&*ns(group)];
                    call![t,setFrame:rect(17.,y,200.,20.)];
                }
                y -= 30.;
                let t = label(host, 13.);
                call![t,setStringValue:&*ns(name)];
                call![t,setFrame:rect(17.,y,118.,20.)];
                let slider = obj![class!(NSSlider),sliderWithValue:min,minValue:min,maxValue:max,target:target,action:sel!(adjust:)];
                call![slider,setTag:i as isize];
                call![slider,setContinuous:Bool::YES];
                call![slider,setFrame:rect(134.,y,148.,22.)];
                call![slider,setAccessibilityLabel:&*ns(name)];
                call![host,addSubview:slider];
                let value = label(host, 12.);
                call![value,setAlignment:2isize];
                call![value,setTextColor:obj![class!(NSColor),secondaryLabelColor]];
                call![value,setFrame:rect(282.,y,62.,20.)];
                controls.push((slider, value));
            }
            let editor = Self {
                panel,
                controls,
                tabs,
                pages,
            };
            editor.select(1);
            editor
        }
    }
    fn sync(&self, p: Look) {
        unsafe {
            for (i, v) in p.values().into_iter().enumerate() {
                let (slider, label) = self.controls[i];
                call![slider,setDoubleValue:v];
                let text = match CONTROLS[i].3 {
                    "%" => format!("{:.0}%", v * 100.),
                    "×" => format!("{v:.2}×"),
                    "pt" => format!("{v:.2} pt"),
                    "ms" => format!("{v:.0} ms"),
                    _ => format!("{v:.0}"),
                };
                call![label,setStringValue:&*ns(&text)];
            }
        }
    }
}
impl Native {
    pub fn dismiss_editor(&self) {
        if let Some(editor) = self.results.motion.editor.borrow().as_ref() {
            unsafe {
                call![editor.panel,orderOut:nil::<Obj>()];
            }
        }
    }
    pub fn show_controls(&self, p: Look, screen: NSRect) -> f64 {
        unsafe {
            let mut slot = self.results.motion.editor.borrow_mut();
            let editor = slot.get_or_insert_with(Editor::new);
            call![editor.panel,setAppearance:obj![self.panel,appearance]];
            editor.sync(p);
            let ef: NSRect = msg_send![editor.panel, frame];
            let left =
                screen.origin.x + (screen.size.width - WIDTH - ef.size.width - 22.).max(0.) / 2.;
            let x = (left + WIDTH + 22.).min(screen.origin.x + screen.size.width - ef.size.width);
            call![editor.panel,setFrameTopLeftPoint:NSPoint::new(x,screen.origin.y+(screen.size.height+ef.size.height)/2.)];
            call![editor.panel,orderFront:nil::<Obj>()];
            left - PAD
        }
    }
}
impl Native {
    pub fn check_glass(&self) {
        unsafe {
            let m = &self.results.motion;
            let slot = m.editor.borrow();
            let editor = slot.as_ref().unwrap();
            editor.sync(Look::default());
            let host = obj![editor.panel, contentView];
            let bounds: NSRect = msg_send![host, bounds];
            call![host, layoutSubtreeIfNeeded];
            if let Some(dir) = std::env::var_os("WISP_CAPTURE_DIR") {
                let rep = obj![host,bitmapImageRepForCachingDisplayInRect:bounds];
                call![host,cacheDisplayInRect:bounds,toBitmapImageRep:rep];
                let png = obj![rep,representationUsingType:4usize,properties:obj![class!(NSDictionary),dictionary]];
                let path = PathBuf::from(dir).join("editor.png");
                let _: Bool =
                    msg_send![png,writeToFile:&*ns(&path.to_string_lossy()),atomically:Bool::YES];
            }
            call![self.panel,setFrameTopLeftPoint:NSPoint::new(-9000.,-9000.)];
            call![self.panel,orderBack:nil::<Obj>()];
            call![self.panel, display];
            let wait = |s: f64| call![obj![class!(NSRunLoop),mainRunLoop],runUntilDate:obj![class!(NSDate),dateWithTimeIntervalSinceNow:s]];
            wait(0.15);
            if let Some(dir) = std::env::var_os("WISP_PIXEL_DIR") {
                super::pixels::check(self, dir.into());
            }
            let style = Look {
                blur: 46.,
                saturation: 0.73,
                ..Default::default()
            };
            self.style(style);
            let layer = obj![m.glass, layer];
            let content = obj![obj![self.field, superview], layer];
            wait(0.12);
            assert!(
                tune(layer, content, style, true),
                "glass filter unavailable"
            );
            let before: NSRect = msg_send![self.panel, frame];
            m.height.set(Tween::new(self.height()));
            let mut t = m.height.get();
            t.aim(400., 180., Instant::now());
            m.height.set(t);
            let mut t = m.top.get();
            t.aim(166., 130., Instant::now());
            m.top.set(t);
            m.settle.set(4);
            call![m.link.get(),setPaused:Bool::NO];
            wait(0.07);
            let mid = self.height();
            assert!(
                mid > before.size.height - 2. * PAD && mid < 400.,
                "mid animation {mid}"
            );
            wait(0.26);
            assert!(tune(layer, content, style, true));
            let after: NSRect = msg_send![self.panel, frame];
            assert_eq!(
                before.origin.y + before.size.height,
                after.origin.y + after.size.height
            );
            assert_eq!(self.height(), 400.);
            let field: NSRect = msg_send![self.field, frame];
            assert_eq!(field.origin.y, 355.);
            let highlight: NSRect = msg_send![self.results.highlight, frame];
            assert_eq!(highlight.origin.y, 196.);
            let mut shrink = m.height.get();
            shrink.aim(TOP, 120., Instant::now());
            m.height.set(shrink);
            m.settle.set(4);
            call![m.link.get(),setPaused:Bool::NO];
            wait(0.24);
            assert_eq!(self.height(), TOP);
            let field: NSRect = msg_send![self.field, frame];
            assert_eq!(field.origin.y, TOP - 45.);
            call![self.panel,orderOut:nil::<Obj>()];
            println!("Glass filters, editor and display-linked motion passed");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_is_independent() {
        let mut p: Look = serde_json::from_str(r#"{"blur":12,"glide":150}"#).unwrap();
        assert_eq!(p.selection_frost, 0.);
        p.selection_frost = 0.21;
        p.selection_blur = 8.;
        p.preset(2);
        assert_eq!(p.selection_frost, 0.21);
        assert_eq!(p.glide, 150.);
        let saved = serde_json::to_string(&p).unwrap();
        let mut restored: Look = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored, p);
        restored.preset(5);
        assert_eq!(restored.selection_frost, 0.);
        assert_eq!(restored.selection_blur, 12.);
        assert_eq!(restored.blur, 26.);
        assert_eq!(restored.smoke, 0.34);
    }
    #[test]
    fn retarget_without_jump() {
        let start = Instant::now();
        let mut t = Tween::new(100.);
        t.aim(400., 180., start);
        let mid = start + std::time::Duration::from_millis(50);
        let h = t.at(mid);
        assert!(h > 100. && h < 400.);
        t.aim(180., 120., mid);
        assert!((t.at(mid) - h).abs() < 0.001);
        assert_eq!(t.at(mid + std::time::Duration::from_millis(125)), 180.);
        t.aim(320., 0., mid);
        assert_eq!(t.at(mid), 320.);
    }
}
