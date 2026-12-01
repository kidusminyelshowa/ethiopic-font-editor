//! Explorer thumbnails for .kid files: a shell thumbnail provider that
//! shows the `thumbnail.png` Hohe saves inside each project.
//!
//! The picture reading is plain Rust and tested everywhere; the COM part
//! is Windows only. The installer registers the DLL for `.kid` under the
//! current user.

use std::io::{Cursor, Read};

/// The class id Explorer loads; the installer writes the same one.
pub const CLSID_STR: &str = "{6F1C5D9A-3B7E-4C2A-9E1D-8A4B2C7F0E53}";

/// The thumbnail inside a .kid file, as top-down BGRA rows with
/// premultiplied alpha, scaled to fit `size` pixels. Nothing when the file
/// has no thumbnail.
pub fn kid_thumbnail(kid: &[u8], size: u32) -> Option<(u32, u32, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(kid)).ok()?;
    let mut f = zip.by_name("thumbnail.png").ok()?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).ok()?;
    let (w, h, rgba) = decode(&bytes)?;
    Some(scale_bgra(w, h, &rgba, size.max(1)))
}

fn decode(png_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut dec = png::Decoder::new(Cursor::new(png_bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let px = (w * h) as usize;
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => buf[..px * 4].to_vec(),
        png::ColorType::Rgb => {
            buf[..px * 3].as_chunks::<3>().0.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect()
        }
        png::ColorType::GrayscaleAlpha => {
            buf[..px * 2].as_chunks::<2>().0.iter().flat_map(|c| [c[0], c[0], c[0], c[1]]).collect()
        }
        png::ColorType::Grayscale => buf[..px].iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some((w, h, rgba))
}

/// Box-average down (or nearest up) to fit `size`, as premultiplied BGRA.
fn scale_bgra(w: u32, h: u32, rgba: &[u8], size: u32) -> (u32, u32, Vec<u8>) {
    let k = f64::from(size) / f64::from(w.max(h));
    let (nw, nh) = (((f64::from(w) * k).round() as u32).max(1), ((f64::from(h) * k).round() as u32).max(1));
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        let (y0, y1) = ((f64::from(y) / k) as u32, ((f64::from(y + 1) / k).ceil() as u32).clamp(1, h));
        for x in 0..nw {
            let (x0, x1) = ((f64::from(x) / k) as u32, ((f64::from(x + 1) / k).ceil() as u32).clamp(1, w));
            let (mut acc, mut n) = ([0u32; 4], 0u32);
            for sy in y0.min(h - 1)..y1.max(y0.min(h - 1) + 1) {
                for sx in x0.min(w - 1)..x1.max(x0.min(w - 1) + 1) {
                    let i = ((sy * w + sx) * 4) as usize;
                    let a = u32::from(rgba[i + 3]);
                    acc[0] += u32::from(rgba[i + 2]) * a / 255;
                    acc[1] += u32::from(rgba[i + 1]) * a / 255;
                    acc[2] += u32::from(rgba[i]) * a / 255;
                    acc[3] += a;
                    n += 1;
                }
            }
            out.extend(acc.iter().map(|v| (v / n.max(1)) as u8));
        }
    }
    (nw, nh, out)
}

#[cfg(windows)]
mod com;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn png_bytes(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(rgba).unwrap();
        out
    }

    fn kid_with(png: Option<&[u8]>) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut out);
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        z.start_file("project.json", o).unwrap();
        z.write_all(b"{}").unwrap();
        if let Some(p) = png {
            z.start_file("thumbnail.png", o).unwrap();
            z.write_all(p).unwrap();
        }
        z.finish().unwrap();
        out.into_inner()
    }

    #[test]
    fn reads_and_scales_the_thumbnail() {
        // 4x4: left half red, right half see-through.
        let mut rgba = Vec::new();
        for _ in 0..4 {
            for x in 0..4 {
                rgba.extend(if x < 2 { [255, 0, 0, 255] } else { [0, 0, 255, 0] });
            }
        }
        let kid = kid_with(Some(&png_bytes(4, 4, &rgba)));
        let (w, h, bgra) = kid_thumbnail(&kid, 2).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(&bgra[0..4], &[0, 0, 255, 255], "red as BGRA");
        assert_eq!(&bgra[4..8], &[0, 0, 0, 0], "clear stays clear, premultiplied");
        let (w, h, _) = kid_thumbnail(&kid, 256).unwrap();
        assert_eq!((w, h), (256, 256));
        assert!(kid_thumbnail(&kid_with(None), 64).is_none());
        assert!(kid_thumbnail(b"not a zip", 64).is_none());
    }
}
