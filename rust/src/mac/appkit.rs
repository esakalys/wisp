pub mod look;
mod pixels;
use look::{Motion, PAD};
// Native AppKit backend. All AppKit objects belong to the main thread.
use super::*;
use std::cell::RefCell;
use std::ffi::c_void;

#[link(name = "AppKit", kind = "framework")]
#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    static _dispatch_main_q: u8;
    fn dispatch_async_f(queue: *const u8, ctx: *mut c_void, callback: extern "C" fn(*mut c_void));
}

thread_local! {static STATE: RefCell<Option<Wisp>> = const { RefCell::new(None) };}

extern "C" fn deliver(ptr: *mut c_void) {
    // Each queued event transfers one Box to the main queue.
    let event = unsafe { *Box::from_raw(ptr.cast::<Event>()) };
    objc2::rc::autoreleasepool(|_| {
        STATE.with(|slot| {
            let mut state = slot.borrow_mut().take();
            if let Some(app) = state.as_mut() {
                app.event(event);
                slot.replace(state);
            }
        })
    });
}
pub fn forward(rx: async_channel::Receiver<Event>) {
    std::thread::spawn(move || {
        while let Ok(event) = rx.recv_blocking() {
            unsafe {
                dispatch_async_f(
                    &raw const _dispatch_main_q,
                    Box::into_raw(Box::new(event)).cast(),
                    deliver,
                )
            }
        }
    });
}
pub fn run(smoke: bool) {
    let app = objc2::rc::autoreleasepool(|_| unsafe {
        let app = obj![class!(NSApplication), sharedApplication];
        let _: Bool = msg_send![app,setActivationPolicy:1isize];
        STATE.with(|slot| slot.replace(Some(Wisp::new(smoke))));
        app
    });
    unsafe { call![app, run] }
}
extern "C" fn can_key(_: &Obj, _: Sel) -> Bool {
    Bool::YES
}
pub fn set_smoke_query(native: &Native, q: &str) {
    unsafe {
        call![native.field,setStringValue:&*ns(q)];
    }
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
pub fn panel() -> (Id, Id) {
    unsafe {
        let mut cls = ClassBuilder::new(c"WispPanel", class!(NSPanel)).unwrap();
        cls.add_method(
            sel!(canBecomeKeyWindow),
            can_key as extern "C" fn(_, _) -> Bool,
        );
        // Borderless nonactivating panel, above normal windows and full-screen Spaces.
        let panel = obj![obj![cls.register(),alloc],initWithContentRect:rect(0.,0.,WIDTH+2.*PAD,MAX_HEIGHT+2.*PAD),styleMask:128usize,backing:2usize,defer:Bool::NO];
        call![panel,setLevel:101isize];
        call![panel,setCollectionBehavior:257usize];
        call![panel,setHidesOnDeactivate:Bool::NO];
        // Let Liquid Glass draw the edge without a second window-frame outline.
        call![panel,setHasShadow:Bool::NO];
        call![panel,setOpaque:Bool::NO];
        call![panel,setBackgroundColor:obj![class!(NSColor),clearColor]];
        let bounds = rect(0., 0., WIDTH, MAX_HEIGHT);
        let content = obj![obj![class!(NSView),alloc],initWithFrame:bounds];
        call![content,setAutoresizingMask:18usize];
        // AppKit composites regular frosted glass with the desktop. Keep the controls
        // inside its designated content view so the material stays behind them.
        let glass = if let Some(glass_class) = objc2::runtime::AnyClass::get(c"NSGlassEffectView") {
            let view = obj![obj![glass_class,alloc],initWithFrame:bounds];
            call![view,setStyle:0isize];
            call![view,setCornerRadius:24f64];
            call![view,setContentView:content];
            view
        } else {
            let view = obj![obj![class!(NSVisualEffectView),alloc],initWithFrame:bounds];
            call![view,setMaterial:13isize];
            call![view,setBlendingMode:0isize];
            call![view,setState:1isize];
            call![view,setWantsLayer:Bool::YES];
            let layer = obj![view, layer];
            call![layer,setCornerRadius:24f64];
            call![layer,setMasksToBounds:Bool::YES];
            call![view,addSubview:content];
            view
        };
        let root = obj![panel, contentView];
        call![root,setWantsLayer:Bool::YES];
        call![glass,setFrame:rect(PAD,PAD,WIDTH,MAX_HEIGHT)];
        call![glass,setAutoresizingMask:18usize];
        call![root,addSubview:glass];
        call![content, release];
        call![glass, release];
        (panel, content)
    }
}

extern "C" fn click(_: &Obj, _: Sel, sender: Id) {
    let tag: isize = unsafe { msg_send![sender, tag] };
    send(Event::Click(tag as usize))
}
const WIDTH: f64 = 750.;
pub const MAX_HEIGHT: f64 = 474.;
const ROW: f64 = 38.;
const HEADER: f64 = 28.;
const TOP: f64 = 62.;
fn slots(rows: &[Row], height: f64) -> impl Iterator<Item = (bool, f64, f64)> + '_ {
    let mut top = TOP;
    let mut previous = "";
    rows.iter().take(9).map(move |row| {
        let heading = row.kind != previous;
        if heading {
            top += HEADER;
        }
        previous = row.kind;
        let h = if row.card.is_some() { 124. } else { ROW };
        top += h;
        (heading, height - top, h)
    })
}
fn panel_height(rows: &[Row]) -> f64 {
    slots(rows, MAX_HEIGHT)
        .take_while(|(_, y, _)| *y >= 10.)
        .last()
        .map_or(TOP, |(_, bottom, _)| MAX_HEIGHT - bottom + 10.)
}
pub fn page(rows: &[Row], pos: usize, previous: usize) -> (usize, &[Row]) {
    // Keep the viewport anchored until the selection crosses a fully visible edge.
    let mut start = previous.clamp(pos.saturating_sub(8), pos);
    loop {
        let n = slots(&rows[start..], MAX_HEIGHT)
            .take_while(|(_, y, _)| *y >= 10.)
            .count();
        if rows.is_empty() || start + n > pos {
            return (start, &rows[start..start + n]);
        }
        start += 1;
    }
}
struct Line {
    heading: Id,
    title: Id,
    detail: Id,
    hit: Id,
}
pub struct Results {
    motion: Motion,
    pub(super) body: Id,
    fade: Id,
    section: Id,
    departing: Id,
    selection_face: Id,
    icon_keys: RefCell<Vec<String>>,
    tint: Id,
    highlight: Id,
    lines: Vec<Line>,
    source: Id,
    arrow: Id,
    target: Id,
    hint: Id,
    command_key: Id,
    return_key: Id,
    row_return: Id,
    empty: Id,
}
fn key_symbol(content: Id, name: &str) -> Id {
    unsafe {
        let view = obj![class!(NSImageView), new];
        let image = obj![class!(NSImage),imageWithSystemSymbolName:&*ns(name),accessibilityDescription:nil::<Obj>()];
        call![view,setImage:image];
        call![view,setImageScaling:3usize];
        call![view,setContentTintColor:obj![class!(NSColor),secondaryLabelColor]];
        call![content,addSubview:view];
        call![view, release];
        view
    }
}
fn label(content: Id, size: f64) -> Id {
    unsafe {
        let text = obj![class!(NSTextField),labelWithString:&*ns("")];
        call![text,setFont:obj![class!(NSFont),systemFontOfSize:size]];
        call![text,setLineBreakMode:5usize];
        call![text,setMaximumNumberOfLines:1isize];
        call![content,addSubview:text];
        text
    }
}
fn surface(content: Id, radius: f64) -> Id {
    unsafe {
        let view = obj![class!(NSView), new];
        call![view,setWantsLayer:Bool::YES];
        call![obj![view,layer],setCornerRadius:radius];
        call![content,addSubview:view];
        call![view, release];
        view
    }
}
fn gradient(white: f64, alphas: &[f64]) -> Id {
    unsafe {
        let layer = obj![class!(CAGradientLayer), layer];
        let colors = obj![class!(NSMutableArray), array];
        for &alpha in alphas {
            let cg: *const c_void = msg_send![
                obj![class!(NSColor),colorWithWhite:white,alpha:alpha],
                CGColor
            ];
            call![colors,addObject:cg.cast_mut().cast::<Obj>()];
        }
        call![layer,setColors:colors];
        layer
    }
}
impl Results {
    pub fn new(content: Id) -> Self {
        unsafe {
            let motion = Motion::new(content);
            let tint = surface(content, 0.);
            call![tint,setAutoresizingMask:18usize];
            let highlight = if let Some(cls) = objc2::runtime::AnyClass::get(c"NSGlassEffectView") {
                let view = obj![obj![cls,alloc],initWithFrame:rect(8.,0.,WIDTH-16.,38.)];
                call![view,setCornerRadius:13f64];
                call![content,addSubview:view];
                call![view, release];
                view
            } else {
                surface(content, 12.)
            };
            let selection_face = if objc2::runtime::AnyClass::get(c"NSGlassEffectView").is_some() {
                let face = obj![class!(NSView), new];
                call![face,setWantsLayer:Bool::YES];
                call![highlight,setContentView:face];
                call![face, release];
                face
            } else {
                highlight
            };
            let body = surface(content, 0.);
            call![body,setClipsToBounds:Bool::YES];
            call![obj![body,layer],setMasksToBounds:Bool::YES];
            let fade = gradient(0., &[0., 1., 1., 0.85, 0.42, 0.10, 0., 0.]);
            call![fade,setStartPoint:NSPoint::new(0.5,0.)];
            call![fade,setEndPoint:NSPoint::new(0.5,1.)];
            call![obj![body,layer],setMask:fade];
            let section = label(content, 12.);
            let departing = label(content, 12.);
            call![departing,setTextColor:obj![class!(NSColor),secondaryLabelColor]];
            call![departing,setAlphaValue:0f64];
            call![section,setTextColor:obj![class!(NSColor),secondaryLabelColor]];
            let mut cls = ClassBuilder::new(c"WispRowTarget", class!(NSObject)).unwrap();
            cls.add_method(sel!(choose:), click as extern "C" fn(_, _, _));
            let click_target = obj![cls.register(), new];
            let source = label(content, 24.);
            let arrow = label(content, 19.);
            let target = label(content, 24.);
            for t in [source, arrow, target] {
                call![t,setAlignment:1isize];
            }
            let hint = label(content, 12.);
            call![hint,setAlignment:2isize];
            call![hint,setTextColor:obj![class!(NSColor),secondaryLabelColor]];
            let command_key = key_symbol(content, "command");
            let return_key = key_symbol(content, "return");
            let row_return = key_symbol(body, "return");
            let empty = label(content, 12.);
            call![empty,setAlignment:2isize];
            call![empty,setTextColor:obj![class!(NSColor),secondaryLabelColor]];
            let lines = (0..11isize)
                .map(|_| {
                    let heading = label(body, 12.);
                    call![heading,setTextColor:obj![class!(NSColor),secondaryLabelColor]];
                    let title = label(body, 14.);
                    let detail = label(body, 12.);
                    call![detail,setAlignment:2isize];
                    call![detail,setTextColor:obj![class!(NSColor),secondaryLabelColor]];
                    let hit = obj![class!(NSButton), new];
                    call![hit,setTransparent:Bool::YES];
                    call![hit,setTarget:click_target];
                    call![hit,setAction:sel!(choose:)];
                    call![body,addSubview:hit];
                    call![hit, release];
                    Line {
                        heading,
                        title,
                        detail,
                        hit,
                    }
                })
                .collect();
            Self {
                motion,
                body,
                fade,
                section,
                departing,
                selection_face,
                icon_keys: RefCell::new(vec![String::new(); 11]),
                tint,
                highlight,
                lines,
                source,
                arrow,
                target,
                hint,
                command_key,
                return_key,
                row_return,
                empty,
            }
        }
    }
}
fn fill(view: Id, white: f64, alpha: f64) {
    unsafe {
        let color = obj![class!(NSColor),colorWithWhite:white,alpha:alpha];
        let cg: *const c_void = msg_send![color, CGColor];
        call![obj![view,layer],setBackgroundColor:cg]
    }
}
impl Native {
    pub fn layout(&self, _rows: &[Row]) {
        unsafe {
            let height = self.height();
            let content = obj![self.field, superview];
            each(obj![content, subviews], |v| {
                if v != self.results.tint
                    && v != self.results.motion.smoke
                    && v != self.results.motion.opacity
                {
                    call![v,setAutoresizingMask:8usize];
                }
            });
            call![self.field,setFrame:rect(18.,height-45.,533.,27.)];
            call![self.results.body,setFrame:rect(0.,height-MAX_HEIGHT,WIDTH,MAX_HEIGHT-TOP-HEADER)];
        }
    }
    pub fn hovered_row(&self, x: f64, y: f64) -> Option<usize> {
        unsafe {
            let body = self.results.body;
            let point: NSPoint =
                msg_send![body,convertPoint:NSPoint::new(x,y),fromView:nil::<Obj>()];
            let contains = |r: NSRect| {
                point.x >= r.origin.x
                    && point.x < r.origin.x + r.size.width
                    && point.y >= r.origin.y
                    && point.y < r.origin.y + r.size.height
            };
            // Use the live clip and hit frames, including animated scroll offsets.
            if !contains(msg_send![self.results.fade, frame]) {
                return None;
            }
            self.results.lines.iter().find_map(|line| {
                let hidden: Bool = msg_send![line.hit, isHidden];
                if hidden.as_bool() || !contains(msg_send![line.hit, frame]) {
                    return None;
                }
                let tag: isize = msg_send![line.hit, tag];
                usize::try_from(tag).ok()
            })
        }
    }
    fn clear_icon(&self, i: usize) {
        let mut keys = self.results.icon_keys.borrow_mut();
        if !keys[i].is_empty() {
            keys[i] = String::new();
            unsafe {
                call![self.icons[i],setImage:nil::<Obj>()];
            }
        }
    }
    fn icon(&self, i: usize, row: &Row, y: f64) {
        unsafe {
            let icon = self.icons[i];
            if row.card.is_some() {
                self.clear_icon(i);
                call![icon,setHidden:Bool::YES];
                return;
            }
            let key = row.id();
            let mut keys = self.results.icon_keys.borrow_mut();
            if keys[i] != key {
                keys[i] = key;
                let image = match row.kind {
                    "App" | "File" => obj![ws(),iconForFile:&*ns(&row.path)],
                    _ => {
                        let symbol = match row.name.as_str() {
                            "Files" => "folder",
                            "Calculator" => "plus.forwardslash.minus",
                            "Settings" => "gearshape",
                            "Apps" => "square.grid.2x2",
                            _ if row.kind == "Copy" => "equal",
                            _ => "chevron.right",
                        };
                        obj![class!(NSImage),imageWithSystemSymbolName:&*ns(symbol),accessibilityDescription:nil::<Obj>()]
                    }
                };
                call![icon,setImage:image];
            }
            call![icon,setFrame:rect(21.,y+8.,22.,22.)];
            call![icon,setHidden:Bool::NO];
        }
    }
    pub fn paint(&self, app: &Wisp) {
        unsafe {
            let (start, rows) = app.visible();

            let r = &self.results;
            let height = self.height();
            self.style(app.p.look);
            call![r.highlight,setHidden:Bool::from(rows.is_empty())];
            call![r.empty,setHidden:Bool::from(app.files_pending || !rows.is_empty() || app.input.is_empty())];
            if rows.is_empty() {
                let msg = match app.input.as_str() {
                    "files " => "Type a file or folder name",
                    "calculator " => "Try 100 USD or 5 km to mi",
                    _ => "No matches",
                };
                call![r.empty,setFrame:rect(557.,height-40.,WIDTH-576.,18.)];
                call![r.empty,setStringValue:&*ns(msg)];
            }
            let hint = match app.rows.get(app.pos).map(|row| row.kind) {
                Some("File" | "App") => "Show in Finder",
                Some("Copy") => "Copy",
                _ => "",
            };
            call![r.hint,setStringValue:&*ns(hint)];
            let hidden = app.input.is_empty() || hint.is_empty();
            let command = hint == "Show in Finder";
            let center = height - 31.;
            let end = if command { 692. } else { 710. };
            call![r.hint,setFrame:rect(565.,center-9.,end-565.,18.)];
            call![r.command_key,setFrame:rect(698.,center-5.,12.,12.)];
            call![r.return_key,setFrame:rect(715.,center-6.,14.,14.)];
            call![r.hint,setHidden:Bool::from(hidden)];
            call![r.command_key,setHidden:Bool::from(hidden||!command)];
            call![r.return_key,setHidden:Bool::from(hidden)];
            call![r.row_return,setHidden:Bool::YES];
            for t in [r.source, r.arrow, r.target] {
                call![t,setHidden:Bool::YES];
            }
            let section_name = |row: &Row| match row.kind {
                "App" if app.input.is_empty() => "Suggestions",
                "App" => "Applications",
                "File" => "Files",
                "Setting" => "Settings",
                _ => row.card.as_ref().map_or("Calculator", |card| card.heading),
            };
            call![r.section,setHidden:Bool::from(rows.is_empty())];
            if let Some(first) = rows.first() {
                call![r.section,setStringValue:&*ns(section_name(first))];
                if r.motion.returning() && rows.len() > 1 {
                    call![r.departing,setStringValue:&*ns(section_name(&rows[1]))];
                } else if start > 0 {
                    call![r.departing,setStringValue:&*ns(section_name(&app.rows[start-1]))];
                }
            }
            // One extra row on either edge slides through the clipping boundary.
            let mut page = rows
                .iter()
                .zip(slots(rows, MAX_HEIGHT))
                .enumerate()
                .map(|(i, (row, slot))| (i, row, slot))
                .collect::<Vec<_>>();
            if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
                if start > 0 {
                    let prev = &app.rows[start - 1];
                    let gap = if prev.kind != first.kind { HEADER } else { 0. };
                    page.push((9, prev, (false, MAX_HEIGHT - TOP - HEADER + gap, ROW)));
                }
                if let Some(next) = app.rows.get(start + rows.len()) {
                    let header = next.kind != last.kind;
                    let bottom = slots(rows, MAX_HEIGHT).last().unwrap().1;
                    page.push((
                        10,
                        next,
                        (header, bottom - ROW - if header { HEADER } else { 0. }, ROW),
                    ));
                }
            }
            for (i, line) in r.lines.iter().enumerate() {
                if !page.iter().any(|(idx, _, _)| *idx == i) {
                    self.clear_icon(i);
                    for view in [
                        line.title,
                        line.heading,
                        line.detail,
                        line.hit,
                        self.icons[i],
                    ] {
                        call![view,setHidden:Bool::YES];
                    }
                }
            }
            for (i, row, (header, y, h)) in page {
                self.icon(i, row, y);
                let line = &r.lines[i];
                let frame = rect(8., y, WIDTH - 16., h);
                let show_header = header && i != 0 && !(i == 1 && r.motion.returning());
                call![line.heading,setHidden:Bool::from(!show_header)];
                if show_header {
                    let section = section_name(row);
                    call![line.heading,setStringValue:&*ns(section)];
                    call![line.heading,setFrame:rect(19.,y+h+4.,300.,18.)];
                }

                call![line.title,setHidden:Bool::from(row.card.is_some())];
                call![line.detail,setHidden:Bool::from(row.card.is_some())];
                if let Some(card) = &row.card {
                    let y = y + height - MAX_HEIGHT;
                    for (t, x, width, text) in [
                        (r.source, 24., 315., card.source.as_str()),
                        (r.arrow, 340., 70., card.symbol),
                        (r.target, 411., 315., row.name.as_str()),
                    ] {
                        call![t,setFrame:rect(x,y+45.,width,34.)];
                        call![t,setStringValue:&*ns(text)];
                        call![t,setHidden:Bool::NO];
                    }
                } else {
                    let detail = match row.kind {
                        "App" => {
                            if i < 9 && start + i == app.pos {
                                call![r.row_return,setFrame:rect(715.,y+13.,14.,14.)];
                                call![r.row_return,setHidden:Bool::NO];
                            }
                            ""
                        }
                        "File" => Path::new(&row.path)
                            .parent()
                            .and_then(Path::file_name)
                            .and_then(|s| s.to_str())
                            .unwrap_or("File"),
                        _ => app.detail(row),
                    };
                    call![line.detail,setStringValue:&*ns(detail)];
                    call![line.detail,setFrame:rect(535.,y+10.,198.,18.)];

                    call![line.title,setStringValue:&*ns(&row.name.replace('\n'," "))];
                    call![line.title,setFrame:rect(52.,y+9.,478.,20.)];
                }
                call![line.hit,setAccessibilityLabel:&*ns(&row.name)];
                call![line.hit,setFrame:frame];
                let index = match i {
                    9 => start - 1,
                    10 => start + rows.len(),
                    _ => start + i,
                };
                call![line.hit,setTag:index as isize];
                call![line.hit,setHidden:Bool::NO];
            }
        }
    }
    pub fn check_frame(&self, app: &Wisp, step: u8) {
        unsafe {
            let content = self.results.motion.glass;
            let opaque: Bool = msg_send![self.panel, isOpaque];
            assert!(!opaque.as_bool());
            let shadow: Bool = msg_send![self.panel, hasShadow];
            assert!(!shadow.as_bool());
            if let Some(cls) = objc2::runtime::AnyClass::get(c"NSGlassEffectView") {
                let native: Bool = msg_send![content,isKindOfClass:cls];
                assert!(native.as_bool());
                let selected: Bool = msg_send![self.results.highlight,isKindOfClass:cls];
                assert!(selected.as_bool());
                let style: isize = msg_send![content, style];
                assert_eq!(style, 0);
                let host = obj![content, contentView];
                assert_eq!(obj![self.field, superview], host);
            }
            call![content, layoutSubtreeIfNeeded];
            let bounds: NSRect = msg_send![content, bounds];
            let rows = app.visible().1;
            let height = panel_height(&app.rows).max(panel_height(rows));
            assert_eq!(bounds.size, NSSize::new(WIDTH, height));
            let field: NSRect = msg_send![self.field, frame];
            assert_eq!(field.origin.y, height - 45.);
            assert_eq!(field.origin.x, 18.);
            if rows.is_empty() && !app.input.is_empty() && !app.files_pending {
                assert_eq!(height, TOP);
                let empty: NSRect = msg_send![self.results.empty, frame];
                assert!(empty.origin.x > field.origin.x + field.size.width);
                let hidden: Bool = msg_send![self.results.empty, isHidden];
                assert!(!hidden.as_bool());
            }
            let hint: NSRect = msg_send![self.results.hint, frame];
            assert_eq!(hint.origin.y, height - 40.);
            if !rows.is_empty() {
                let last: NSRect = msg_send![self.results.lines[rows.len() - 1].hit, frame];
                assert_eq!(last.origin.y + panel_height(rows) - MAX_HEIGHT, 10.);
            }
            for (i, row) in rows.iter().enumerate() {
                let title = if row.card.is_some() {
                    self.results.target
                } else {
                    self.results.lines[i].title
                };
                let mut f: NSRect = msg_send![title, frame];
                if row.card.is_none() {
                    f.origin.y += height - MAX_HEIGHT;
                }
                let hidden: Bool = msg_send![title, isHidden];
                assert!(
                    !hidden.as_bool()
                        && f.origin.y >= 8.
                        && f.origin.y + f.size.height <= height - TOP
                );
                assert_eq!(string(obj![title, stringValue]), row.name);
            }
            if let Some(dir) = std::env::var_os("WISP_CAPTURE_DIR") {
                let rep = obj![content,bitmapImageRepForCachingDisplayInRect:bounds];
                call![content,cacheDisplayInRect:bounds,toBitmapImageRep:rep];
                let png = obj![rep,representationUsingType:4usize,properties:obj![class!(NSDictionary),dictionary]];
                let path = PathBuf::from(dir).join(format!("appkit-{step}.png"));
                let ok: Bool =
                    msg_send![png,writeToFile:&*ns(&path.to_string_lossy()),atomically:Bool::YES];
                assert!(ok.as_bool());
            }
        }
    }
}
