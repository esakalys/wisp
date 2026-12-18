//! Composite only two test-owned windows. View cache snapshots omit backdrop effects.
use super::*;
use look::Look;
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCreateImageFromArray(
        bounds: NSRect,
        windows: *const c_void,
        options: u32,
    ) -> *const c_void;
    fn CGImageRelease(image: *const c_void);
    fn CFArrayCreate(
        allocator: *const c_void,
        values: *const *const c_void,
        count: isize,
        callbacks: *const c_void,
    ) -> *const c_void;
    fn CFRelease(value: *const c_void);
    static CGRectNull: NSRect;
}
pub(super) fn check(n: &Native, dir: PathBuf) {
    unsafe {
        let frame: NSRect = msg_send![n.panel, frame];
        let bg = obj![obj![class!(NSPanel),alloc],initWithContentRect:frame,styleMask:128usize,backing:2usize,defer:Bool::NO];
        call![bg,setHasShadow:Bool::NO];
        let host = obj![bg, contentView];
        for i in 0..27 {
            let stripe = surface(host, 0.);
            call![stripe,setFrame:rect(i as f64*32.,0.,32.,frame.size.height)];
            let color = obj![class!(NSColor),colorWithHue:i as f64/27.,saturation:0.9f64,brightness:if i%2==0{1f64}else{0.45f64},alpha:1f64];
            let cg: *const c_void = msg_send![color, CGColor];
            call![obj![stripe,layer],setBackgroundColor:cg];
        }
        call![bg,orderBack:nil::<Obj>()];
        call![bg, display];
        let id = |w: Id| -> *const c_void {
            let num: isize = msg_send![w, windowNumber];
            num as *const c_void
        };
        let windows = CFArrayCreate(
            std::ptr::null(),
            [id(n.panel), id(bg)].as_ptr(),
            2,
            std::ptr::null(),
        );
        let base = Look {
            opacity: 0.,
            smoke: 0.,
            frost: 0.,
            grain: 0.,
            shadow: 0.,
            blur: 0.,
            ..Look::default()
        };
        let mut reference = Vec::<f64>::new();
        for (name, p) in [
            ("base", base),
            ("blur", Look { blur: 60., ..base }),
            (
                "gray",
                Look {
                    saturation: 0.,
                    ..base
                },
            ),
            (
                "opaque",
                Look {
                    opacity: 1.,
                    ..base
                },
            ),
            ("shadow", Look { shadow: 1., ..base }),
            ("normal", Look::default()),
            ("smoked", {
                let mut p = Look::default();
                p.preset(2);
                p
            }),
        ] {
            n.style(p);
            call![n.panel, display];
            call![obj![class!(NSRunLoop),mainRunLoop],runUntilDate:obj![class!(NSDate),dateWithTimeIntervalSinceNow:0.15f64]];
            let image = CGWindowListCreateImageFromArray(CGRectNull, windows, 1);
            assert!(!image.is_null());
            let rep = obj![obj![class!(NSBitmapImageRep),alloc],initWithCGImage:image];
            let png = obj![rep,representationUsingType:4usize,properties:obj![class!(NSDictionary),dictionary]];
            let path = dir.join(format!("glass-{name}.png"));
            let ok: Bool =
                msg_send![png,writeToFile:&*ns(&path.to_string_lossy()),atomically:Bool::YES];
            assert!(ok.as_bool());
            // Sample the empty part of the header, away from text and selection.
            let width: isize = msg_send![rep, pixelsWide];
            let scale = width as f64 / frame.size.width;
            let mut samples = Vec::new();
            for x in 330..620 {
                let c = obj![rep,colorAtX:(x as f64*scale) as isize,y:(78.*scale) as isize];
                let rgb = obj![c,colorUsingColorSpace:obj![class!(NSColorSpace),sRGBColorSpace]];
                let green: f64 = msg_send![rgb, greenComponent];
                let red: f64 = msg_send![rgb, redComponent];
                samples.push(green - red);
            }
            if name == "base" {
                reference = samples.clone();
            }
            let delta = samples
                .iter()
                .zip(&reference)
                .map(|(a, b)| (a - b).abs())
                .sum::<f64>()
                / samples.len() as f64;
            let chroma = samples.iter().map(|x| x.abs()).sum::<f64>() / samples.len() as f64;
            match name {
                "base" => assert!(chroma > 0.25),
                "blur" => assert!(delta > 0.08 && chroma > 0.1),
                "opaque" | "gray" => assert!(chroma < 0.05),
                "shadow" => assert!(delta < 0.02),
                _ => assert!(chroma > 0.05),
            }
            call![rep, release];
            CGImageRelease(image);
        }
        n.style(Look::default());
        let wait = |s: f64| call![obj![class!(NSRunLoop),mainRunLoop],runUntilDate:obj![class!(NSDate),dateWithTimeIntervalSinceNow:s]];
        wait(0.10);
        // A vertical glide over vertical stripes should preserve the material.
        let mut values = vec![];
        let mut travel = 0f64;
        let initial: NSRect = msg_send![n.results.highlight, frame];
        for i in 0..28 {
            if i == 1 {
                n.test_glide(TOP + HEADER + ROW);
            }
            if i == 14 {
                n.test_glide(TOP + HEADER);
            }
            wait(0.018);
            let f: NSRect = msg_send![n.results.highlight, frame];
            travel = travel.max((initial.origin.y - f.origin.y).abs());
            assert_eq!(f.size.height, ROW);
            let image = CGWindowListCreateImageFromArray(CGRectNull, windows, 1);
            let rep = obj![obj![class!(NSBitmapImageRep),alloc],initWithCGImage:image];
            let width: isize = msg_send![rep, pixelsWide];
            let scale = width as f64 / frame.size.width;
            let y = ((frame.size.height - PAD - f.origin.y - f.size.height / 2.) * scale) as isize;
            let mut sum = 0.;
            for x in 330..620 {
                let c = obj![rep,colorAtX:(x as f64*scale)as isize,y:y];
                let rgb = obj![c,colorUsingColorSpace:obj![class!(NSColorSpace),sRGBColorSpace]];
                let red: f64 = msg_send![rgb, redComponent];
                sum += red;
            }
            values.push((sum / 290. * 255.).round() as i32);
            call![rep, release];
            CGImageRelease(image);
        }
        assert!(travel > ROW - 1.);
        let variation = values.iter().max().unwrap() - values.iter().min().unwrap();
        assert!(
            variation <= 3,
            "Selection material changed during motion: {values:?}"
        );
        println!("Moving selection passed, variation {variation}/255");
        CFRelease(windows);
        call![bg,orderOut:nil::<Obj>()];
        call![bg, release];
    }
}

pub(super) fn scroll_frame(n: &Native, dir: PathBuf) {
    unsafe {
        call![n.panel, display];
        call![class!(CATransaction), flush];
        let id: isize = msg_send![n.panel, windowNumber];
        let windows = CFArrayCreate(
            std::ptr::null(),
            [id as *const c_void].as_ptr(),
            1,
            std::ptr::null(),
        );
        let image = CGWindowListCreateImageFromArray(CGRectNull, windows, 1);
        assert!(!image.is_null());
        let rep = obj![obj![class!(NSBitmapImageRep),alloc],initWithCGImage:image];
        let png = obj![rep,representationUsingType:4usize,properties:obj![class!(NSDictionary),dictionary]];
        let path = dir.join("scroll.png");
        let ok: Bool =
            msg_send![png,writeToFile:&*ns(&path.to_string_lossy()),atomically:Bool::YES];
        assert!(ok.as_bool());
        call![rep, release];
        CGImageRelease(image);
        CFRelease(windows);
    }
}
