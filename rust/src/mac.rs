use super::*;
use objc2::{
    class, msg_send,
    runtime::{AnyObject as Obj, Bool, ClassBuilder, Sel},
    sel,
};
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};
use std::ptr::null_mut as nil;
type Id = *mut Obj;
static EVENTS: std::sync::OnceLock<async_channel::Sender<Event>> = std::sync::OnceLock::new();
fn send(e: Event) {
    if let Some(tx) = EVENTS.get() {
        let _ = tx.try_send(e);
    }
}
fn string(p: Id) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { (&*p.cast::<NSString>()).to_string() }
}
fn ns(s: &str) -> objc2::rc::Retained<NSString> {
    NSString::from_str(s)
}
macro_rules! obj {($($arg:tt)*)=>{{let x:Id=msg_send![$($arg)*];x}}}
macro_rules! call {($($arg:tt)*)=>{{let _:()=msg_send![$($arg)*];}}}
fn ws() -> Id {
    unsafe { obj![class!(NSWorkspace), sharedWorkspace] }
}
fn menu_icon() -> Id {
    unsafe {
        let bundle = obj![class!(NSBundle), mainBundle];
        let path = obj![bundle,pathForResource:&*ns("WispTemplate"),ofType:&*ns("png")];
        if path.is_null() {
            return nil();
        }
        let image = obj![obj![class!(NSImage),alloc],initWithContentsOfFile:path];
        if !image.is_null() {
            call![image,setSize:NSSize::new(18.,18.)];
            call![image,setTemplate:Bool::YES];
            call![image, autorelease];
        }
        image
    }
}
fn paste() -> Id {
    unsafe { obj![class!(NSPasteboard), generalPasteboard] }
}
pub fn copy(s: &str) {
    unsafe {
        let _: isize = msg_send![paste(), clearContents];
        let _: Bool = msg_send![paste(),setString:&*ns(s),forType:&*ns("public.utf8-plain-text")];
    }
}
pub fn open(s: &str) {
    unsafe {
        let _: Bool = msg_send![ws(),openFile:&*ns(s)];
    }
}
pub fn reveal(s: &str) {
    unsafe {
        let _: Bool = msg_send![ws(),selectFile:&*ns(s),inFileViewerRootedAtPath:&*ns("")];
    }
}
pub fn logged_in() -> bool {
    unsafe {
        let s: isize = msg_send![obj![class!(SMAppService), mainAppService], status];
        s == 1
    }
}
pub fn login(on: bool) -> bool {
    unsafe {
        let svc = obj![class!(SMAppService), mainAppService];
        let mut err: Id = nil();
        let ok: Bool = if on {
            msg_send![svc,registerAndReturnError:&mut err]
        } else {
            msg_send![svc,unregisterAndReturnError:&mut err]
        };
        ok.as_bool()
    }
}
#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}
fn each(arr: Id, mut f: impl FnMut(Id)) {
    if arr.is_null() {
        return;
    }
    unsafe {
        let count: usize = msg_send![arr, count];
        for i in 0..count {
            f(obj![arr,objectAtIndex:i])
        }
    }
}
pub fn running(mut f: impl FnMut(String, String)) {
    unsafe {
        each(obj![ws(), runningApplications], |a| {
            let policy: isize = msg_send![a, activationPolicy];
            if policy != 0 {
                return;
            }
            let path = string(obj![obj![a, bundleURL], path]);
            if !path.is_empty() {
                f(path, string(obj![a, localizedName]))
            }
        })
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Pair(u32, u32);
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> Id;
    fn InstallEventHandler(
        t: Id,
        f: extern "C" fn(Id, Id, Id) -> i32,
        n: u32,
        k: *const Pair,
        data: Id,
        out: *mut Id,
    ) -> i32;
    fn GetEventParameter(
        e: Id,
        k: u32,
        t: u32,
        actual: *mut u32,
        len: u32,
        size: *mut u32,
        out: *mut Pair,
    ) -> i32;
    fn RegisterEventHotKey(code: u32, mods: u32, id: Pair, t: Id, opts: u32, out: *mut Id) -> i32;
    fn UnregisterEventHotKey(h: Id) -> i32;
}
pub fn motion(code: u16, flags: usize) -> Option<Event> {
    let control = flags & (15 << 17) == 1 << 18;
    match code {
        38 if control => Some(Event::Move(1)),
        40 if control => Some(Event::Move(-1)),
        125 => Some(Event::Move(1)),
        126 => Some(Event::Move(-1)),
        _ => None,
    }
}
extern "C" fn hot(_: Id, e: Id, _: Id) -> i32 {
    unsafe {
        let mut id = Pair(0, 0);
        if GetEventParameter(
            e,
            u32::from_be_bytes(*b"----"),
            u32::from_be_bytes(*b"hkid"),
            nil(),
            8,
            nil(),
            &mut id,
        ) == 0
        {
            send(Event::Hot(id.1 as usize))
        }
        0
    }
}
extern "C" fn changed(_: &Obj, _: Sel, _: Id) {
    send(Event::Edit)
}
extern "C" fn lost(_: &Obj, _: Sel, _: Id) {
    send(Event::Hide)
}
extern "C" fn active(_: &Obj, _: Sel, _: Id) {
    send(Event::Activated)
}
pub fn front() -> String {
    unsafe {
        string(obj![
            obj![obj![ws(), frontmostApplication], bundleURL],
            path
        ])
    }
}
extern "C" fn settings(_: &Obj, _: Sel, _: Id) {
    send(Event::Hot(COMMANDS.len()))
}

pub mod appkit;
pub struct Native {
    results: appkit::Results,
    panel: Id,
    field: Id,
    hooks: Vec<Id>,
    button: Id,
    icons: Vec<Id>,
}
impl Native {
    pub fn new(tx: async_channel::Sender<Event>, smoke: bool) -> Self {
        unsafe {
            let (panel, content) = appkit::panel();
            let _ = EVENTS.set(tx);
            let mut cls = ClassBuilder::new(c"WispObserver", class!(NSObject)).unwrap();
            cls.add_method(
                sel!(controlTextDidChange:),
                changed as extern "C" fn(_, _, _),
            );
            cls.add_method(sel!(lost:), lost as extern "C" fn(_, _, _));
            cls.add_method(sel!(settings:), settings as extern "C" fn(_, _, _));
            cls.add_method(sel!(active:), active as extern "C" fn(_, _, _));
            let delegate = obj![cls.register(), new];
            call![obj![ws(),notificationCenter],addObserver:delegate,selector:sel!(active:),name:&*ns("NSWorkspaceDidActivateApplicationNotification"),object:nil::<Obj>()];
            let results = appkit::Results::new(content);
            let field = obj![class!(NSTextField), new];
            call![field,setBordered:Bool::NO];
            call![field,setDrawsBackground:Bool::NO];
            call![field,setFocusRingType:1usize];
            call![field,setFont:obj![class!(NSFont),systemFontOfSize:19f64]];
            call![field,setPlaceholderString:&*ns("Search apps and files")];
            call![field,setDelegate:delegate];
            call![content,addSubview:field];
            call![content,setWantsLayer:Bool::YES];
            let layer = obj![content, layer];
            call![layer,setCornerRadius:24f64];
            call![layer,setMasksToBounds:Bool::YES];
            let icons = (0..11)
                .map(|_| {
                    let icon = obj![class!(NSImageView), new];
                    call![results.body,addSubview:icon];
                    icon
                })
                .collect();
            call![obj![class!(NSNotificationCenter),defaultCenter],addObserver:delegate,selector:sel!(lost:),name:&*ns("NSWindowDidResignKeyNotification"),object:panel];
            let mut button = nil();
            if smoke && std::env::var_os("WISP_CHECK_ICON").is_some() {
                let image = menu_icon();
                assert!(!image.is_null());
                let template: Bool = msg_send![image, isTemplate];
                let size: NSSize = msg_send![image, size];
                assert!(template.as_bool());
                assert_eq!(size, NSSize::new(18., 18.));
            }
            if !smoke {
                let status =
                    obj![obj![class!(NSStatusBar),systemStatusBar],statusItemWithLength:-1f64];
                let _ = obj![status, retain];
                button = obj![status, button];
                call![button,setImage:menu_icon()];
                call![button,setImagePosition:2isize];
                call![button,setAccessibilityLabel:&*ns("Wisp")];
                call![button,setTarget:delegate];
                call![button,setAction:sel!(settings:)];
                InstallEventHandler(
                    GetApplicationEventTarget(),
                    hot,
                    1,
                    &Pair(u32::from_be_bytes(*b"keyb"), 5),
                    nil(),
                    nil(),
                );
            }
            let block = block2::RcBlock::new(move |e: Id| -> Id {
                let key: Bool = msg_send![panel, isKeyWindow];
                if !key.as_bool() {
                    return e;
                }
                let code: u16 = msg_send![e, keyCode];
                let flags: usize = msg_send![e, modifierFlags];
                let cmd = flags & (1 << 20) != 0;
                if let Some(event) = motion(code, flags) {
                    send(event);
                    return nil();
                }
                let ev = match code {
                    53 => Event::Hide,
                    36 | 76 => Event::Choose(cmd),
                    43 if cmd => Event::Hot(COMMANDS.len()),
                    0 | 7 | 8 | 9 if cmd => {
                        let sel = match code {
                            0 => sel!(selectAll:),
                            7 => sel!(cut:),
                            8 => sel!(copy:),
                            _ => sel!(paste:),
                        };
                        let _: Bool = msg_send![obj![class!(NSApplication),sharedApplication],sendAction:sel,to:nil::<Obj>(),from:nil::<Obj>()];
                        return nil();
                    }
                    _ => return e,
                };
                send(ev);
                nil()
            });
            let _ = obj![class!(NSEvent),addLocalMonitorForEventsMatchingMask:1024usize,handler:&*block];
            Self {
                panel,
                field,
                results,
                hooks: vec![],
                button,
                icons,
            }
        }
    }
    pub fn configure(&mut self, p: &Settings) {
        unsafe {
            for h in self.hooks.drain(..) {
                UnregisterEventHotKey(h);
            }
            let mut failed = false;
            let mut specs = vec![p.shortcut.as_str()];
            specs.extend(COMMANDS.iter().map(|k| {
                if p.enabled(k) {
                    p.shortcuts.get(*k).map(String::as_str).unwrap_or("")
                } else {
                    ""
                }
            }));

            for (i, s) in specs.into_iter().enumerate() {
                if s.is_empty() {
                    continue;
                }
                let mut parts = s.rsplit('+');
                let key = parts.next().unwrap();
                let mods = parts.fold(0, |m, k| {
                    m | match k {
                        "ctrl" => 4096,
                        "option" => 2048,
                        "cmd" => 256,
                        "shift" => 512,
                        _ => 0,
                    }
                });
                let code = match key {
                    "space" => 49,
                    "tab" => 48,
                    "return" => 36,
                    _ => "asdfhgzxcv_bqweryt123465=97-80]ou[ip_lj'k;\\,/nm."
                        .find(key)
                        .unwrap_or(255),
                };
                let mut h = nil();
                if mods != 0
                    && code < 255
                    && RegisterEventHotKey(
                        code as u32,
                        mods,
                        Pair(12345, i as u32),
                        GetApplicationEventTarget(),
                        // Reserve Command-Space when Wisp is the primary launcher.
                        u32::from(i == 0 && code == 49 && mods == 256),
                        &mut h,
                    ) == 0
                {
                    if i == 0 {
                        eprintln!("Wisp registered {s}");
                    }
                    self.hooks.push(h)
                } else {
                    failed = true
                }
            }
            if !self.button.is_null() {
                let fallback = if obj![self.button, image].is_null() {
                    "W"
                } else {
                    ""
                };
                let warning = if failed { " !" } else { "" };
                call![self.button,setTitle:&*ns(&format!("{fallback}{warning}"))];
            }
            let a = obj![class!(NSAppearance),appearanceNamed:&*ns(if p.appearance=="light"{"NSAppearanceNameAqua"}else{"NSAppearanceNameDarkAqua"})];
            call![self.panel,setAppearance:a]
        }
    }
    pub fn visible(&self) -> bool {
        unsafe {
            let v: Bool = msg_send![self.panel, isVisible];
            v.as_bool()
        }
    }
    pub fn hide(&self) {
        self.dismiss_editor();
        unsafe { call![self.panel,orderOut:nil::<Obj>()] }
    }
    pub fn select_query(&self) {
        unsafe {
            call![self.field,selectText:nil::<Obj>()];
        }
    }
    pub fn query(&self) -> String {
        unsafe { string(obj![self.field, stringValue]) }
    }
    pub fn show(&self, s: &str, look: Option<appkit::look::Look>) {
        unsafe {
            call![self.field,setStringValue:&*ns(s)];
            let point: NSPoint = msg_send![class!(NSEvent), mouseLocation];
            let mut screen = obj![class!(NSScreen), mainScreen];
            each(obj![class!(NSScreen), screens], |s| {
                let b: NSRect = msg_send![s, frame];
                if point.x >= b.origin.x
                    && point.y >= b.origin.y
                    && point.x < b.origin.x + b.size.width
                    && point.y < b.origin.y + b.size.height
                {
                    screen = s
                }
            });
            let f: NSRect = msg_send![screen, visibleFrame];
            let frame: NSRect = msg_send![self.panel, frame];
            let top = (appkit::MAX_HEIGHT + (f.size.height - appkit::MAX_HEIGHT) * 0.58)
                .min(f.size.height);
            let top = top + appkit::look::PAD;
            let x = f.origin.x + (f.size.width - frame.size.width) / 2.;
            let x = if let Some(p) = look {
                self.show_controls(p, f)
            } else {
                self.dismiss_editor();
                x
            };
            call![self.panel,setFrameTopLeftPoint:NSPoint::new(x,f.origin.y+top)];
            call![self.panel,makeKeyAndOrderFront:nil::<Obj>()];
            let _: Bool = msg_send![self.panel,makeFirstResponder:self.field];
            call![obj![self.field,currentEditor],setSelectedRange:NSRange::new(s.encode_utf16().count(),0)]
        }
    }
}

impl Native {
    pub fn has_hook(&self) -> bool {
        !self.hooks.is_empty()
    }
    pub fn test_edit(&self, text: &str) {
        unsafe {
            assert!(!obj![self.field, currentEditor].is_null());
            call![self.field,setStringValue:&*ns(text)];
            call![obj![class!(NSNotificationCenter),defaultCenter],postNotificationName:&*ns("NSControlTextDidChangeNotification"),object:self.field];
        }
    }
}
pub fn dialog(save: bool) -> Option<PathBuf> {
    unsafe {
        let panel = if save {
            let p = obj![class!(NSSavePanel), savePanel];
            call![p,setNameFieldStringValue:&*ns("Wisp.json")];
            p
        } else {
            obj![class!(NSOpenPanel), openPanel]
        };
        let response: isize = msg_send![panel, runModal];
        if response != 1 {
            return None;
        }
        Some(PathBuf::from(string(obj![obj![panel, URL], path])))
    }
}
