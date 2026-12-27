//! Counts the frames that come late while the bar slides in and out and a panel opens and closes, over moving windows. All of it is outside of every
//! monitor. Not part of the program.
//!
//! To use it for a while:
//! 1. Add `"Graphics_Capture"` and `"Win32_System_WinRT_Direct3D11"` to the features of `windows` in `Cargo.toml`.
//! 2. Put the function at the end of `crates/shell/src/render.rs`, and this before `if name == "layers"` in `run`:
//!    `if name == "pace" { return pace(&gfx, &mut st, scale); }`
//! 3. In `Glass::style`, print whether `frosted` worked. If not, this times plain glass and looks wonderful.
//! 4. Delete `target/fast/smooth.exe`, then `cargo build -p smooth-shell --profile fast`.
//! 5. `smooth --render pace scale=1.625`, with the scale of the monitor times the size in the settings. A frame counts as late after 9 ms, which is meant for
//!    164 Hz. `SMOOTH_PLAIN=1` is glass without the clear edge, `TWICE=1` has twice the islands.
//! 6. Take all of it out again.

fn pace(gfx: &Rc<Gfx>, st: &mut State, scale: f32) -> Result<()> {
    use crate::surface::{Cx, Surface};
    use smooth_compose::{glass::Backdrop, parts::Lens, Behind, GlassStyle};
    use windows::core::{w, Interface};
    use windows::Graphics::Capture::*;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::*};
    use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
    use windows::Win32::System::WinRT::Direct3D11::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::UI::Color as C;
    use windows::UI::Composition::*;
    use windows_numerics::{Vector2, Vector3};
    pick(st, "tray-apart");
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    let lens = Lens::new(gfx)?;
    let (pw, ph) = (4096.0 * scale, 700.0 * scale);
    let ctx = Ctx { apps: 0, monitor: 0, w: 4096.0, h: 700.0 };
    let motion = smooth_motion::Motion::default();
    unsafe {
        let class = w!("PaceTest");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: class, ..Default::default() });
        // Outside of every monitor.
        let make = |w: f32, h: f32| CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP, class, None, WS_POPUP, -30000, -30000, w as i32, h as i32, None, None, None, None);
        let own = Compositor::new()?;
        let mut keep = vec![];
        let mut fill = |h: HWND, w: f32, hh: f32, a: C, b: C, line: C, step: f32| -> Result<ContainerVisual> {
            let ground = own.CreateSpriteVisual()?;
            ground.SetSize(Vector2 { X: w, Y: hh })?;
            let g = own.CreateLinearGradientBrush()?;
            g.ColorStops()?.Append(&own.CreateColorGradientStopWithOffsetAndColor(0.0, a)?)?;
            g.ColorStops()?.Append(&own.CreateColorGradientStopWithOffsetAndColor(1.0, b)?)?;
            ground.SetBrush(&g)?;
            let lines = own.CreateContainerVisual()?;
            let ink = own.CreateColorBrushWithColor(line)?;
            for i in -1..(w / step) as i32 {
                let v = own.CreateSpriteVisual()?;
                v.SetSize(Vector2 { X: 5.0, Y: hh })?;
                v.SetOffset(Vector3 { X: i as f32 * step, Y: 0.0, Z: 0.0 })?;
                v.SetBrush(&ink)?;
                lines.Children()?.InsertAtTop(&v)?;
            }
            for i in 0..(hh / step) as i32 {
                let v = own.CreateSpriteVisual()?;
                v.SetSize(Vector2 { X: w, Y: 5.0 })?;
                v.SetOffset(Vector3 { X: 0.0, Y: i as f32 * step, Z: 0.0 })?;
                v.SetBrush(&ink)?;
                ground.Children()?.InsertAtTop(&v)?;
            }
            ground.Children()?.InsertAtTop(&lines)?;
            let t = own.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
            t.SetRoot(&ground)?;
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            keep.push((t, ground));
            Ok(lines)
        };
        let me = make(10.0, 10.0)?;
        let (one, two) = (make(5120.0, 2160.0)?, make(300.0 * scale, 400.0 * scale)?);
        let c = |r, g, b| C { A: 255, R: r, G: g, B: b };
        let lines = fill(one, 5120.0, 2160.0, c(20, 90, 230), c(250, 110, 20), c(255, 255, 255), 44.0)?;
        let _more = fill(two, 300.0 * scale, 400.0 * scale, c(20, 170, 90), c(200, 220, 40), c(10, 40, 20), 30.0)?;
        let mut behind = Behind::new(gfx, me.0 as isize, (pw, ph), smooth_compose::glass::BAR_HAZE * scale, smooth_compose::glass::BAR_BEND, (smooth_compose::glass::HAZE.0 * scale, smooth_compose::glass::HAZE.1 * scale));
        let place = |dx: i32| [(one.0 as isize, (0, ph as i32 - 2160, 5120, ph as i32)), (two.0 as isize, (dx, (330.0 * scale) as i32, dx + (300.0 * scale) as i32, (730.0 * scale) as i32))];
        if let Some(b) = &mut behind {
            b.show(&place(200));
            let _ = b.frame(false, (0, ph as i32 - 150, pw as i32, ph as i32), 667.0 * scale);
            let _ = b.frame(true, (0, 0, 100, 100), 0.0);
        }
        let style = GlassStyle::new(gfx, Backdrop::Live, scale, 0.0, behind.as_ref().map(|b| b.pictures()))?;
        let stage = gfx.compositor.CreateContainerVisual()?;
        stage.SetSize(Vector2 { X: pw, Y: ph })?;
        if let Some(b) = &behind {
            stage.Children()?.InsertAtBottom(&b.hidden)?;
        }
        let _ = SetWindowPos(me, None, -30000, -20000, pw as i32, ph as i32, SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = ShowWindow(me, SW_SHOWNOACTIVATE);
        let target = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(me, false)?;
        target.SetRoot(&stage)?;
        let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
        // As many as on the bar.
        let mut others = vec![];
        let mut carriers = vec![];
        for (i, w) in [Island::Cpu, Island::Gpu, Island::Disk, Island::Pill, Island::Apps].into_iter().enumerate() {
            let w = What::Island(w);
            let (ww, hh) = views::size(st, &gfx.shared, ctx, &w);
            let s = Surface::new(&cx, &style, (pw, ph), &w, rect(20.0 + 560.0 * i as f32, 690.0 - hh, ww, hh), (0.0, 1.0))?;
            s.glass.show()?;
            let k = smooth_compose::play::Carrier::new(gfx, &s.glass)?;
            stage.Children()?.InsertAtTop(&k.visual)?;
            carriers.push(k);
            others.push(s);
            if std::env::var_os("TWICE").is_some() {
                let s = Surface::new(&cx, &style, (pw, ph), &w, rect(20.0 + 560.0 * i as f32, 590.0 - hh, ww, hh), (0.0, 1.0))?;
                s.glass.show()?;
                stage.Children()?.InsertAtTop(&s.glass.root)?;
                others.push(s);
            }
        }
        let (small, big) = (What::Island(Island::Status), What::Start);
        let at = |st: &State, w: &What| {
            let (w, h) = views::size(st, &gfx.shared, ctx, w);
            rect(4076.0 - w, 690.0 - h, w, h)
        };
        let mut s = Surface::new(&cx, &style, (pw, ph), &small, at(st, &small), (1.0, 1.0))?;
        s.glass.show()?;
        let k = smooth_compose::play::Carrier::new(gfx, &s.glass)?;
        stage.Children()?.InsertAtTop(&k.visual)?;
        carriers.push(k);
        let (mut dev, mut dc) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut dc))?;
        let (dev, dc): (ID3D11Device, ID3D11DeviceContext) = (dev.unwrap(), dc.unwrap());
        let d: windows::Graphics::DirectX::Direct3D11::IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
        let item = GraphicsCaptureItem::CreateFromVisual(&stage)?;
        let pool = Direct3D11CaptureFramePool::Create(&d, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size()?)?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: 10_000 });
        session.StartCapture()?;
        let _ = &dc;
        let t00 = Instant::now();
        let watch = |s: &mut Surface, ms: u64| {
            let (t0, mut v) = (Instant::now(), vec![]);
            while t0.elapsed() < Duration::from_millis(ms) {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                let _ = lines.SetOffset(Vector3 { X: (t00.elapsed().as_millis() as f32 / 20.0) % 44.0, Y: 0.0, Z: 0.0 });
                s.tick(Instant::now());
                while let Ok(f) = pool.TryGetNextFrame() {
                    if let Ok(t) = f.SystemRelativeTime() {
                        v.push(t.Duration as f64 / 10_000.0);
                    }
                    let _ = f.Close();
                }
                std::thread::sleep(Duration::from_micros(500));
            }
            v
        };
        watch(&mut s, 700);
        let say = |name: &str, v: Vec<Vec<f64>>| {
            let mut gaps: Vec<f64> = v.iter().flat_map(|v| v.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>()).collect();
            gaps.sort_by(f64::total_cmp);
            let late = gaps.iter().filter(|g| **g > 9.0).count();
            println!("{name}: {} frames, {late} late, worst {:.0} ms", gaps.len(), gaps.last().copied().unwrap_or(0.0));
        };
        // The bar comes and goes.
        let (mut come, mut go) = (vec![], vec![]);
        for _ in 0..2 {
            for (i, k) in carriers.iter().enumerate() {
                k.leave(smooth_compose::play::Away { x: 60.0, y: 76.0 * scale, scale: 0.72 }, motion.sink(), motion.wave(i as f32 * 100.0), motion.popover())?;
            }
            go.push(watch(&mut s, 600));
            for (i, k) in carriers.iter().enumerate() {
                k.enter(smooth_compose::play::Away { x: 100.0, y: 76.0 * scale, scale: 0.5 }, motion.emerge(0.5), motion.wave(i as f32 * 250.0), motion.content_out())?;
            }
            come.push(watch(&mut s, 700));
        }
        say("bar in ", come);
        say("bar out", go);
        let (mut open, mut close) = (vec![], vec![]);
        for _ in 0..2 {
            for (what, v) in [(&big, &mut open), (&small, &mut close)] {
                let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
                s.update(&cx, what, at(st, what), views::topic::ALL, motion.panel())?;
                if let Some(b) = behind.as_mut().filter(|_| *what == big) {
                    let r = at(st, what);
                    let _ = b.frame(true, (((r.x * scale) as i32 - 40).max(0), ((r.y * scale) as i32 - 40).max(0), pw as i32, ph as i32), 0.0);
                }
                v.push(watch(&mut s, 600));
                watch(&mut s, 300);
                s.glass.settle()?;
                watch(&mut s, 600);
            }
        }
        say("panel opens ", open);
        say("panel closes", close);
        for h in [one, two, me] {
            let _ = DestroyWindow(h);
        }
    }
    Ok(())
}
