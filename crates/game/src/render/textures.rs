//! The textures made by tools/blender, compressed as the GPU reads them.

use wgpu::util::{DeviceExt, TextureDataOrder};

/// Without it no texture can be read. Every PC graphics card has it.
pub const FEATURE: wgpu::Features = wgpu::Features::TEXTURE_COMPRESSION_BC;

/// Two texture arrays with the same layers.
pub struct Surfaces {
    /// Color, and roughness in alpha.
    pub colors: wgpu::TextureView,
    /// The first two parts of the normal.
    pub normals: wgpu::TextureView,
}

/// Of everything built and of the ground, in the order of [`crate::shapes::Texture`].
pub fn materials(device: &wgpu::Device, queue: &wgpu::Queue) -> Surfaces {
    let bytes = include_bytes!("../../assets/materials.tex");
    load(device, queue, "materials", bytes)
}

/// Of creatures and hands, in the order of [`crate::figures::Model::skin`].
pub fn skins(device: &wgpu::Device, queue: &wgpu::Queue) -> Surfaces {
    load(
        device,
        queue,
        "skins",
        include_bytes!("../../assets/skins.tex"),
    )
}

/// Pictures of leaves with their outline in alpha, in the order of tools/blender/foliage.py.
pub fn foliage(device: &wgpu::Device, queue: &wgpu::Queue) -> Surfaces {
    let bytes = include_bytes!("../../assets/foliage.tex");
    load(device, queue, "leaves", bytes)
}

pub fn sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("surfaces"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    })
}

pub fn entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    super::fragment_entry(
        binding,
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
    )
}

/// Size, layers and mips, then the data. Written by `write_textures` in tools/blender/kit.py.
fn header(bytes: &[u8]) -> Option<([u32; 3], &[u8], &[u8])> {
    let (magic, rest) = bytes.split_at_checked(4)?;
    let (numbers, data) = rest.split_at_checked(12)?;
    if magic != b"TEXS" || !data.len().is_multiple_of(2) {
        return None;
    }
    let numbers: [u32; 3] = bytemuck::pod_read_unaligned(numbers);
    let [size, layers, mips] = numbers;
    // Blocks of 16 bytes for 4x4 texels.
    let blocks: usize = (0..mips)
        .map(|mip| ((size >> mip) as usize / 4).pow(2))
        .sum();
    let (colors, normals) = data.split_at(data.len() / 2);
    (colors.len() == blocks * 16 * layers as usize).then_some((numbers, colors, normals))
}

fn load(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, bytes: &[u8]) -> Surfaces {
    // The files are part of the program, and a test reads them.
    let ([size, layers, mips], colors, normals) = header(bytes).expect("a broken texture file");
    let texture = |format, data| {
        let descriptor = wgpu::TextureDescriptor {
            label: Some(label),
            size: super::extent_layers([size; 2], layers),
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        device
            .create_texture_with_data(queue, &descriptor, TextureDataOrder::LayerMajor, data)
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
    };
    Surfaces {
        colors: texture(wgpu::TextureFormat::Bc3RgbaUnormSrgb, colors),
        normals: texture(wgpu::TextureFormat::Bc5RgUnorm, normals),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{figures::Model, shapes::Texture};

    #[test]
    fn the_files_have_a_layer_for_everything() {
        let layers = |bytes| header(bytes).unwrap().0[1];
        let materials = include_bytes!("../../assets/materials.tex");
        assert_eq!(layers(materials), Texture::Thatch as u32 + 1);
        assert_eq!(layers(include_bytes!("../../assets/foliage.tex")), 14);
        let skins = layers(include_bytes!("../../assets/skins.tex"));
        assert!(Model::ALL.iter().all(|model| model.skin() < skins));
    }
}
