//! Writes `assets/rune-cal.ico` from the same glyph the tray uses: `cargo run -p rune-cal --example make_icon`.

fn main() {
    let sizes = [16u32, 24, 32, 48, 64, 128];
    let images: Vec<Vec<u8>> = sizes.iter().map(|&n| bmp_image(n)).collect();
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (n, img) in sizes.iter().zip(&images) {
        out.extend([*n as u8, *n as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((img.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend(img);
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rune-cal.ico");
    std::fs::write(&path, out).unwrap();
    println!("wrote {}", path.display());
}

/// One ICO entry as an uncompressed 32-bit bitmap (bottom-up BGRA plus an empty AND mask).
fn bmp_image(n: u32) -> Vec<u8> {
    let rgba = rune_cal::tray::icon_rgba(n);
    let mut v = Vec::new();
    v.extend(40u32.to_le_bytes());
    v.extend(n.to_le_bytes());
    v.extend((n * 2).to_le_bytes());
    v.extend([1, 0, 32, 0]);
    v.extend([0u8; 24]);
    for y in (0..n).rev() {
        for x in 0..n {
            let i = ((y * n + x) * 4) as usize;
            v.extend([rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    let mask_row = n.div_ceil(32) * 4;
    v.extend(std::iter::repeat_n(0u8, (mask_row * n) as usize));
    v
}
