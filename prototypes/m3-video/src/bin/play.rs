// SPDX-License-Identifier: Zlib

//! Decodes a video with Media Foundation and DXVA, keeping every frame as a Direct3D 11 texture.
//! Usage: play <file.mp4> <adapter-index|-1> <paced:0|1> [software:0|1]
//! Prints frame counts, whether frames are GPU textures, and process CPU use.

use std::time::{Duration, Instant};

use m3_video::{attributes, startup};
use windows::Win32::Foundation::{FILETIME, HMODULE};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::core::{HSTRING, Interface, Result};

fn cpu_100ns() -> u64 {
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: valid out pointers for the current process handle.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u).ok() };
    let f = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    f(k) + f(u)
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let path = a.get(1).expect("usage: play <file> <adapter> <paced> [software]");
    let adapter_idx: i32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(-1);
    let paced = a.get(3).is_some_and(|s| s == "1");
    let software = a.get(4).is_some_and(|s| s == "1");
    startup()?;
    // SAFETY: Direct3D and Media Foundation calls with valid arguments; out pointers are locals.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut adapters = Vec::new();
        let mut i = 0;
        while let Ok(ad) = factory.EnumAdapters1(i) {
            let d = ad.GetDesc1()?;
            let name = String::from_utf16_lossy(&d.Description).trim_end_matches('\0').to_owned();
            println!("adapter {i}: {name}");
            adapters.push(ad);
            i += 1;
        }
        let mut device: Option<ID3D11Device> = None;
        let flags = D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        if adapter_idx >= 0 {
            let ad = &adapters[adapter_idx as usize];
            D3D11CreateDevice(ad, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut device), None, None)?;
        } else {
            D3D11CreateDevice(None, windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut device), None, None)?;
        }
        let device = device.expect("device");
        let mt: ID3D11Multithread = device.cast()?;
        let _ = mt.SetMultithreadProtected(true);

        let mut token = 0u32;
        let mut mgr = None;
        MFCreateDXGIDeviceManager(&mut token, &mut mgr)?;
        let mgr = mgr.expect("manager");
        mgr.ResetDevice(&device, token)?;

        let attrs = attributes()?;
        if !software {
            attrs.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &mgr)?;
            attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
        } else {
            attrs.SetUINT32(&MF_SOURCE_READER_DISABLE_DXVA, 1)?;
        }
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_str()), &attrs)?;
        let want = MFCreateMediaType()?;
        want.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        want.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        reader.SetCurrentMediaType(stream, None, &want)?;
        let got = reader.GetCurrentMediaType(stream)?;
        let size = got.GetUINT64(&MF_MT_FRAME_SIZE)?;
        println!("output NV12 {}x{}", size >> 32, size & 0xffff_ffff);

        let (mut frames, mut gpu_frames, mut cpu_frames) = (0u64, 0u64, 0u64);
        let (mut late, mut max_late) = (0u64, Duration::ZERO);
        let mut first_ts: Option<i64> = None;
        let mut last_tex = None;
        let (mut tex_desc_printed, mut gap_max, mut last_t) = (false, Duration::ZERO, Instant::now());
        let cpu0 = cpu_100ns();
        let t0 = Instant::now();
        loop {
            let (mut flags_out, mut ts) = (0u32, 0i64);
            let mut sample: Option<IMFSample> = None;
            reader.ReadSample(stream, 0, None, Some(&mut flags_out), Some(&mut ts), Some(&mut sample))?;
            if flags_out & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            let Some(sample) = sample else { continue };
            frames += 1;
            let buf = sample.GetBufferByIndex(0)?;
            match buf.cast::<IMFDXGIBuffer>() {
                Ok(dxgi) => {
                    gpu_frames += 1;
                    let mut raw = std::ptr::null_mut();
                    dxgi.GetResource(&ID3D11Texture2D::IID, &mut raw)?;
                    let tex = ID3D11Texture2D::from_raw(raw);
                    if !tex_desc_printed {
                        let mut d = D3D11_TEXTURE2D_DESC::default();
                        tex.GetDesc(&mut d);
                        println!("frame is ID3D11Texture2D {}x{} format={} array={} bind=0x{:x} misc=0x{:x} subresource={}", d.Width, d.Height, d.Format.0, d.ArraySize, d.BindFlags, d.MiscFlags, dxgi.GetSubresourceIndex()?);
                        tex_desc_printed = true;
                    }
                    last_tex = Some(tex);
                }
                Err(_) => cpu_frames += 1,
            }
            if paced {
                let base = *first_ts.get_or_insert(ts);
                let due = Duration::from_nanos(((ts - base) as u64) * 100);
                let now = t0.elapsed();
                if due > now {
                    std::thread::sleep(due - now);
                } else {
                    let l = now - due;
                    if l > Duration::from_millis(8) {
                        late += 1;
                    }
                    max_late = max_late.max(l);
                }
                gap_max = gap_max.max(last_t.elapsed());
                last_t = Instant::now();
            }
        }
        let wall = t0.elapsed();
        let cpu = Duration::from_nanos((cpu_100ns() - cpu0) * 100);
        let logical = std::thread::available_parallelism().map_or(1, |n| n.get());
        println!("frames={frames} gpu_texture_frames={gpu_frames} system_memory_frames={cpu_frames} (last texture kept: {})", last_tex.is_some());
        println!("wall={:.2}s cpu={:.2}s => {:.1}% of one core, {:.1}% of the whole CPU ({logical} threads)", wall.as_secs_f64(), cpu.as_secs_f64(), 100.0 * cpu.as_secs_f64() / wall.as_secs_f64(), 100.0 * cpu.as_secs_f64() / wall.as_secs_f64() / logical as f64);
        if paced {
            println!("paced: frames more than 8 ms late={late}, worst lateness={:.1} ms, longest gap between frames={:.1} ms", max_late.as_secs_f64() * 1e3, gap_max.as_secs_f64() * 1e3);
        } else {
            println!("unpaced throughput: {:.0} fps", frames as f64 / wall.as_secs_f64());
        }
    }
    Ok(())
}
