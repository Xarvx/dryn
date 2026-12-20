// SPDX-License-Identifier: Zlib

//! Writes a synthetic H.264 test video (moving bars and gradient) with the system encoder.
//! Usage: gen <out.mp4> [seconds] [width] [height] [fps]

use m3_video::{attributes, pack, startup};
use windows::Win32::Media::MediaFoundation::*;
use windows::core::{HSTRING, Result};

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(1).expect("usage: gen <out.mp4> [seconds] [w] [h] [fps]");
    let secs: u32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
    let (w, h): (u32, u32) = (a.get(3).and_then(|s| s.parse().ok()).unwrap_or(1920), a.get(4).and_then(|s| s.parse().ok()).unwrap_or(1080));
    let fps: u32 = a.get(5).and_then(|s| s.parse().ok()).unwrap_or(30);
    startup()?;
    // SAFETY: Media Foundation calls with valid arguments; the buffer lock/unlock calls are paired.
    unsafe {
        let attrs = attributes()?;
        attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(out.as_str()), None, &attrs)?;

        let vt_out = MFCreateMediaType()?;
        vt_out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        vt_out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
        vt_out.SetUINT32(&MF_MT_AVG_BITRATE, 8_000_000)?;
        vt_out.SetUINT32(&MF_MT_INTERLACE_MODE, 2)?;
        vt_out.SetUINT64(&MF_MT_FRAME_SIZE, pack(w, h))?;
        vt_out.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1))?;
        vt_out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
        let stream = writer.AddStream(&vt_out)?;

        let vt_in = MFCreateMediaType()?;
        vt_in.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        vt_in.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        vt_in.SetUINT32(&MF_MT_INTERLACE_MODE, 2)?;
        vt_in.SetUINT64(&MF_MT_FRAME_SIZE, pack(w, h))?;
        vt_in.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1))?;
        vt_in.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
        writer.SetInputMediaType(stream, &vt_in, None)?;
        writer.BeginWriting()?;

        let (wu, hu) = (w as usize, h as usize);
        let size = wu * hu * 3 / 2;
        let dur = 10_000_000i64 / i64::from(fps);
        let frames = secs * fps;
        let mut frame = vec![0u8; size];
        for n in 0..frames {
            let t = n as usize;
            for y in 0..hu {
                for x in 0..wu {
                    // Moving diagonal gradient plus vertical bars scrolling right.
                    let g = ((x + y + t * 6) & 255) as u8;
                    let bar = if ((x + t * 8) / 120) % 2 == 0 { 40 } else { 0 };
                    frame[y * wu + x] = g.saturating_add(bar).clamp(16, 235);
                }
            }
            let uv = &mut frame[wu * hu..];
            for y in 0..hu / 2 {
                for x in 0..wu / 2 {
                    uv[y * wu + x * 2] = (64 + ((x + t * 3) & 127)) as u8;
                    uv[y * wu + x * 2 + 1] = (192 - ((y + t * 2) & 127)) as u8;
                }
            }
            let buf = MFCreateMemoryBuffer(size as u32)?;
            let mut p = std::ptr::null_mut();
            buf.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(frame.as_ptr(), p, size);
            buf.Unlock()?;
            buf.SetCurrentLength(size as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buf)?;
            sample.SetSampleTime(i64::from(n) * dur)?;
            sample.SetSampleDuration(dur)?;
            writer.WriteSample(stream, &sample)?;
        }
        writer.Finalize()?;
    }
    println!("wrote {out}");
    Ok(())
}
