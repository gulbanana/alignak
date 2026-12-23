//! The pixels of a cooked `Texture2D`.
//!
//! Reading an asset properly means knowing the properties of every class in the game. A texture's
//! pixels come after them, in a layout that can be recognised without reading them:
//!
//! ```text
//! width, height, slices     u32 each
//! pixel format              its length as u32, then "PF_DXT5\0"
//! first mip, mip count      u32 each
//! for each mip, largest first:
//!     its number            u32
//!     its data              unless that is in the .ubulk file
//!     width, height, depth  u32 each
//! ```
//!
//! The `.ubulk` file starts with the largest mip. Every number is checked against another.

pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha.
    pub pixels: Vec<u8>,
}

/// The largest that an icon could reasonably be.
const MAX_SIDE: u32 = 4096;
const LONGEST_NAME: usize = 32;

enum Format {
    /// Four bytes a pixel: blue, green, red and alpha.
    Bgra,
    /// Sixteen bytes for each square of four by four, also called DXT5.
    Bc3,
}

/// Decodes the largest version of a texture.
pub fn decode(asset: &[u8], bulk: Option<&[u8]>) -> Result<Picture, String> {
    let (width, height, name, mips) = (0..asset.len())
        .filter(|&at| asset[at..].starts_with(b"PF_"))
        .find_map(|at| header(asset, at))
        .ok_or("it isn't a texture")?;
    let format = match name {
        "PF_B8G8R8A8" => Format::Bgra,
        "PF_DXT5" => Format::Bc3,
        other => return Err(format!("its pixel format is {other}")),
    };
    let size = match format {
        Format::Bgra => width * height * 4,
        Format::Bc3 if width % 4 == 0 && height % 4 == 0 => width * height,
        Format::Bc3 => return Err("its size isn't a multiple of four".into()),
    } as usize;

    let dimensions = Some([width, height, 1]);
    // After the first mip's number.
    let inline = mips + 4;
    let data = if numbers(asset, inline) == dimensions {
        bulk.and_then(|bulk| bulk.get(..size))
    } else if numbers(asset, inline + size) == dimensions {
        asset.get(inline..inline + size)
    } else {
        None
    };
    let data = data.ok_or("its pixels are missing")?;

    let pixels = match format {
        Format::Bgra => data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]])
            .collect(),
        Format::Bc3 => {
            let row = width as usize * 4;
            let mut pixels = vec![0; row * height as usize];
            for (n, block) in data.as_chunks::<16>().0.iter().enumerate() {
                let across = width as usize / 4;
                let start = n / across * 4 * row + n % across * 16;
                bcdec_rs::bc3(block, &mut pixels[start..], row);
            }
            pixels
        }
    };
    Ok(Picture {
        width,
        height,
        pixels,
    })
}

/// The width, height, format and place of the first mip, if a format's name here is part of a
/// texture. The asset's list of names has it too.
fn header(asset: &[u8], name_at: usize) -> Option<(u32, u32, &str, usize)> {
    let [width, height, slices] = numbers(asset, name_at.checked_sub(16)?)?;
    let [length, ..] = numbers(asset, name_at - 4)?;
    let length = usize::try_from(length).ok()?;
    let name = asset.get(name_at..name_at + length.min(LONGEST_NAME))?;
    let name = std::str::from_utf8(name.strip_suffix(b"\0")?).ok()?;
    let sides = 1..=MAX_SIDE;
    let plausible = sides.contains(&width) && sides.contains(&height) && slices == 1;
    (plausible && name.len() + 1 == length).then_some((width, height, name, name_at + length + 8))
}

fn numbers(asset: &[u8], at: usize) -> Option<[u32; 3]> {
    let bytes = asset.get(at..at.checked_add(12)?)?;
    let number = |n: usize| u32::from_le_bytes(bytes[n..n + 4].try_into().expect("four bytes"));
    Some([number(0), number(4), number(8)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::testing::{BLUE, RED, blue_bulk, red_asset, texture_asset};

    #[test]
    fn pixels_inside_and_outside_the_asset() {
        for (asset, bulk, colour) in [
            (red_asset(), None, RED),
            (texture_asset("PF_DXT5", None), Some(blue_bulk()), BLUE),
        ] {
            let picture = decode(&asset, bulk.as_deref()).unwrap();
            assert_eq!((picture.width, picture.height), (8, 8));
            assert_eq!(picture.pixels, colour.repeat(64));
        }
    }

    #[test]
    fn anything_else_is_refused() {
        let outside = texture_asset("PF_DXT5", None);
        for (asset, bulk, reason) in [
            (b"PF_DXT5\0".to_vec(), None, "isn't a texture"),
            (outside.clone(), None, "missing"),
            (outside, Some(vec![0; 63]), "missing"),
            (texture_asset("PF_BC7", None), None, "PF_BC7"),
        ] {
            let Err(error) = decode(&asset, bulk.as_deref()) else {
                panic!("expected “{reason}”");
            };
            assert!(error.contains(reason), "{error}");
        }
        let whole = red_asset();
        // All but the padding at the end.
        for length in 0..whole.len() - 8 {
            assert!(decode(&whole[..length], None).is_err());
        }
    }
}
