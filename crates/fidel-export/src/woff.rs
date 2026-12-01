//! WOFF 1.0: an OpenType font with each table zlib-compressed.

/// Wrap sfnt bytes as WOFF. Tables stay uncompressed when that is smaller.
pub fn to_woff(sfnt: &[u8]) -> Result<Vec<u8>, String> {
    let u16_at = |o: usize| sfnt.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]])).ok_or("short font");
    let u32_at = |o: usize| {
        sfnt.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])).ok_or("short font")
    };
    let flavor = u32_at(0)?;
    let n = usize::from(u16_at(4)?);
    let mut tables = Vec::with_capacity(n);
    let mut sfnt_size = 12 + 16 * n as u32;
    for i in 0..n {
        let r = 12 + 16 * i;
        let (tag, sum, off, len) =
            (u32_at(r)?, u32_at(r + 4)?, u32_at(r + 8)? as usize, u32_at(r + 12)? as usize);
        let data = sfnt.get(off..off + len).ok_or("table outside the font")?;
        sfnt_size += (len as u32 + 3) & !3;
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(data, 9);
        let body = if packed.len() < data.len() { packed } else { data.to_vec() };
        tables.push((tag, sum, len as u32, body));
    }
    let mut out = vec![0u8; 44 + 20 * n];
    let mut dir = Vec::with_capacity(20 * n);
    for (tag, sum, orig, body) in &tables {
        let offset = out.len() as u32;
        out.extend_from_slice(body);
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
        for v in [*tag, offset, body.len() as u32, *orig, *sum] {
            dir.extend_from_slice(&v.to_be_bytes());
        }
    }
    let total = out.len() as u32;
    let mut head = Vec::with_capacity(44);
    head.extend_from_slice(b"wOFF");
    head.extend_from_slice(&flavor.to_be_bytes());
    head.extend_from_slice(&total.to_be_bytes());
    head.extend_from_slice(&(n as u16).to_be_bytes());
    head.extend_from_slice(&0u16.to_be_bytes());
    head.extend_from_slice(&sfnt_size.to_be_bytes());
    head.extend_from_slice(&1u16.to_be_bytes());
    head.extend_from_slice(&0u16.to_be_bytes());
    head.extend_from_slice(&[0u8; 20]);
    out[..44].copy_from_slice(&head);
    out[44..44 + 20 * n].copy_from_slice(&dir);
    Ok(out)
}
