//! Reads a rendered texture back and saves it as an image.

use std::{error::Error, fs, path::Path, sync::mpsc};

/// Saves an 8-bit RGBA or BGRA texture as a BMP file. Blocks until the GPU is done, so it is
/// for tools only. `texture` needs `COPY_SRC`.
pub fn save_bmp(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    path: &Path,
) -> Result<(), Box<dyn Error>> {
    let red_first = match texture.format().remove_srgb_suffix() {
        wgpu::TextureFormat::Rgba8Unorm => true,
        wgpu::TextureFormat::Bgra8Unorm => false,
        other => return Err(format!("cannot save a {other:?} texture").into()),
    };

    let (width, height) = (texture.width(), texture.height());
    let bytes_per_row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("capture"),
        size: u64::from(bytes_per_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);

    let (sender, receiver) = mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        // The receiver only goes away if this function already failed.
        let _ = sender.send(result);
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    receiver.recv()??;

    let pixels = buffer.get_mapped_range(..)?;
    let rows = pixels
        .chunks_exact(bytes_per_row as usize)
        .map(|row| &row[..width as usize * 4]);
    fs::write(path, encode_bmp(width, height, rows, red_first))?;
    Ok(())
}

/// Encodes a 24-bit BMP from rows of 4-byte pixels, top row first.
fn encode_bmp<'a>(
    width: u32,
    height: u32,
    rows: impl DoubleEndedIterator<Item = &'a [u8]>,
    red_first: bool,
) -> Vec<u8> {
    const HEADER_SIZE: u32 = 54;
    let row_size = (width * 3).next_multiple_of(4);
    let padding = (row_size - width * 3) as usize;
    let image_size = row_size * height;

    let mut bmp = Vec::with_capacity((HEADER_SIZE + image_size) as usize);
    // BITMAPFILEHEADER
    bmp.extend_from_slice(b"BM");
    for value in [HEADER_SIZE + image_size, 0, HEADER_SIZE] {
        bmp.extend_from_slice(&value.to_le_bytes());
    }
    // BITMAPINFOHEADER; a positive height means the bottom row comes first.
    for value in [40, width, height] {
        bmp.extend_from_slice(&value.to_le_bytes());
    }
    for value in [1u16, 24] {
        bmp.extend_from_slice(&value.to_le_bytes());
    }
    for value in [0, image_size, 0, 0, 0, 0] {
        bmp.extend_from_slice(&value.to_le_bytes());
    }

    for row in rows.rev() {
        for &[a, b, c, _] in row.as_chunks::<4>().0 {
            bmp.extend_from_slice(&if red_first { [c, b, a] } else { [a, b, c] });
        }
        bmp.extend(std::iter::repeat_n(0, padding));
    }
    bmp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bmp_is_bottom_up_bgr_with_padded_rows() {
        let top = [1, 2, 3, 255];
        let bottom = [4, 5, 6, 255];
        let encode = |red_first| encode_bmp(1, 2, [&top[..], &bottom[..]].into_iter(), red_first);

        let bmp = encode(true);
        assert_eq!(bmp.len(), 54 + 8);
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!(bmp[2..6], 62u32.to_le_bytes());
        assert_eq!(bmp[10..14], 54u32.to_le_bytes());
        assert_eq!(bmp[18..26], [1, 0, 0, 0, 2, 0, 0, 0]);
        assert_eq!(bmp[54..], [6, 5, 4, 0, 3, 2, 1, 0]);

        assert_eq!(encode(false)[54..], [4, 5, 6, 0, 1, 2, 3, 0]);
    }
}
