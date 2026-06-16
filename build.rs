use std::fs::File;
use std::io::Write;
use std::path::Path;

fn main() {
    let out_dir = std::env::var("OUT_DIR").unwrap();
    let icon_path = Path::new(&out_dir)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("icon.ico");

    // Generate a minimal placeholder icon
    create_placeholder_icon(&icon_path).expect("Failed to create icon");

    winres::WindowsResource::new()
        .set_icon(icon_path.to_str().unwrap())
        .compile()
        .expect("Failed to embed icon");
}

fn create_placeholder_icon(path: &Path) -> std::io::Result<()> {
    let mut file = File::create(path)?;

    // ICO Header (6 bytes)
    file.write_all(&[0x00, 0x00])?; // Reserved
    file.write_all(&[0x01, 0x00])?; // Number of images = 1
    file.write_all(&[0x01, 0x00])?; // Number of directory entries = 1

    // Image Directory Entry (16 bytes)
    file.write_all(&[32])?; // Width: 32px
    file.write_all(&[32])?; // Height: 32px
    file.write_all(&[0])?; // Color count (0 = true color)
    file.write_all(&[0])?; // Reserved
    file.write_all(&[1, 0])?; // Color planes
    file.write_all(&[32, 0])?; // Bits per pixel (32-bit RGBA)

    let image_data_size: u32 = 4136; // 40 byte header + 32*32*4 pixel data
    let image_data_offset: u32 = 22; // Offset to image data

    file.write_all(&image_data_size.to_le_bytes())?;
    file.write_all(&image_data_offset.to_le_bytes())?;

    // BMP DIB Header (40 bytes - BITMAPINFOHEADER)
    file.write_all(&40u32.to_le_bytes())?; // Header size
    file.write_all(&32i32.to_le_bytes())?; // Width
    file.write_all(&64i32.to_le_bytes())?; // Height (2x for ICO format)
    file.write_all(&1u16.to_le_bytes())?; // Planes
    file.write_all(&32u16.to_le_bytes())?; // Bits per pixel
    file.write_all(&0u32.to_le_bytes())?; // Compression
    file.write_all(&0u32.to_le_bytes())?; // Image size
    file.write_all(&0i32.to_le_bytes())?; // XPM
    file.write_all(&0i32.to_le_bytes())?; // YPM
    file.write_all(&0u32.to_le_bytes())?; // Colors used
    file.write_all(&0u32.to_le_bytes())?; // Important colors

    // Pixel data: 32x32 BGRA (bottom-up in BMP format)
    // Blue gradient background with orange square in center
    for y in 0..32 {
        for x in 0..32 {
            let (b, g, r, a) = if x >= 10 && x < 22 && y >= 10 && y < 22 {
                // Orange square in center
                (40, 140, 255, 255)
            } else {
                // Blue gradient background
                let intensity = ((x + y) * 4) as u8;
                (200 + intensity, 100, 50, 255)
            };
            file.write_all(&[b, g, r, a])?;
        }
    }

    // AND mask (128 bytes - all zeros for fully opaque)
    file.write_all(&vec![0u8; 128])?;

    Ok(())
}
