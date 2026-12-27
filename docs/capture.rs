//! Records a surface as the compositor shows it, frame by frame, without anything on screen. Not part of the program.
//!
//! To use it for a while:
//! 1. Add `"Graphics_Capture"` and `"Win32_System_WinRT_Direct3D11"` to the features of `windows` in `Cargo.toml`.
//! 2. Put the function at the end of `crates/shell/src/render.rs`, and this before `if name == "layers"` in `run`:
//!    `if name == "capture" { return capture(&gfx, &mut st, scale, args.get(1).map_or(".", |s| s.as_str())); }`
//! 3. Change the steps in the middle to what you want to see. Each one changes the state, updates the surface and is watched.
//! 4. `cargo build -p smooth-shell --target-dir target/lint`, then `smooth --render capture <an empty folder>`. Every frame becomes a picture, named
//!    after the step and the milliseconds since it began.
//! 5. Take all of it out again.

fn capture(gfx: &Rc<Gfx>, st: &mut State, scale: f32, dir: &str) -> Result<()> {
    use crate::surface::{Cx, Surface};
    use smooth_compose::{glass::Backdrop, parts::Lens, GlassStyle};
    use windows::core::Interface;
    use windows::Graphics::Capture::*;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*, Dxgi::*};
    use windows::Win32::System::WinRT::Direct3D11::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    pick(st, "tray-quick");
    let main = What::Quick(Quick::Main);
    let lens = Lens::new(gfx)?;
    let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1400.0 };
    let motion = smooth_motion::Motion::default();
    let (w, h) = views::size(st, &gfx.shared, ctx, &main);
    println!("size {w} {h}");
    let style = GlassStyle::new(gfx, Backdrop::Solid, scale, 0.0, None)?;
    let r = rect(0.0, 0.0, w, h);
    let size = windows_numerics::Vector2 { X: w * scale, Y: h * scale };
    let stage = gfx.compositor.CreateContainerVisual()?;
    stage.SetSize(size)?;
    let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
    let mut s = Surface::new(&cx, &style, (size.X, size.Y), &main, r, (0.5, 1.0))?;
    s.glass.show()?;
    stage.Children()?.InsertAtTop(&s.glass.root)?;
    unsafe {
        let (mut dev, mut dc) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut dc))?;
        let (dev, dc): (ID3D11Device, ID3D11DeviceContext) = (dev.unwrap(), dc.unwrap());
        let d: windows::Graphics::DirectX::Direct3D11::IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
        let item = GraphicsCaptureItem::CreateFromVisual(&stage)?;
        let pool = Direct3D11CaptureFramePool::Create(&d, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size()?)?;
        let session = pool.CreateCaptureSession(&item)?;
        session.StartCapture()?;
        let watch = |s: &mut Surface, name: &str, ms: u64, save: bool| -> Result<()> {
            let t0 = Instant::now();
            let mut n = 0;
            while t0.elapsed() < Duration::from_millis(ms) {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                s.tick(Instant::now());
                if let Ok(f) = pool.TryGetNextFrame() {
                    let t: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                    let mut de = D3D11_TEXTURE2D_DESC::default();
                    t.GetDesc(&mut de);
                    (de.Usage, de.BindFlags, de.CPUAccessFlags, de.MiscFlags, de.Format) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0, DXGI_FORMAT_B8G8R8A8_UNORM);
                    let mut c = None;
                    dev.CreateTexture2D(&de, None, Some(&mut c))?;
                    let c = c.unwrap();
                    dc.CopyResource(&c, &t);
                    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
                    dc.Map(&c, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
                    let mut px = vec![];
                    for y in 0..de.Height {
                        px.extend_from_slice(std::slice::from_raw_parts((map.pData as *const u8).add((y * map.RowPitch) as usize), de.Width as usize * 4));
                    }
                    dc.Unmap(&c, 0);
                    let _ = f.Close();
                    if save {
                        os::image::save_png(&std::path::Path::new(dir).join(format!("{name}-{:04}.png", t0.elapsed().as_millis())), &Pixels { w: de.Width, h: de.Height, bgra: px })?;
                    }
                    n += 1;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            println!("{name}: {n} frames");
            Ok(())
        };
        watch(&mut s, "0", 500, false)?;
        for (name, lead, ms) in [("1forecast", Lead::Weather, 900), ("2media", Lead::Media, 900), ("3rest", Lead::Rest, 900), ("4half", Lead::Weather, 100), ("5back", Lead::Rest, 900)] {
            st.lead = lead;
            let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
            assert_eq!(views::size(st, &gfx.shared, ctx, &main), (w, h));
            s.update(&cx, &main, r, views::topic::ALL, motion.panel())?;
            watch(&mut s, name, ms, true)?;
        }
    }
    Ok(())
}
