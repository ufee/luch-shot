//! Embeds `brand/luch.ico` as the exe icon (Explorer, taskbar, Alt Tab).
//!
//! No resource compiler and no build dependency: the script writes a `.res` file
//! (RT_ICON per image + one RT_GROUP_ICON) and hands it to the MSVC linker, which
//! takes `.res` files as input.

use std::env;
use std::fs;
use std::path::PathBuf;

const ICO: &str = "brand/luch.ico";
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const GROUP_ID: u16 = 1;
const MOVEABLE_PURE_DISCARDABLE: u16 = 0x1030;
const LANG_NEUTRAL: u16 = 0;

fn main() {
    println!("cargo:rerun-if-changed={ICO}");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }

    let ico = fs::read(ICO).expect("brand/luch.ico");
    let res = icon_res(&ico).expect("brand/luch.ico is not a valid icon file");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("luch-icon.res");
    fs::write(&out, res).expect("write luch-icon.res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The `.res` image of an `.ico`: its images as RT_ICON 1..n and a group directory.
fn icon_res(ico: &[u8]) -> Option<Vec<u8>> {
    if u16_at(ico, 0)? != 0 || u16_at(ico, 2)? != 1 {
        return None;
    }
    let count = u16_at(ico, 4)?;

    let mut res = Vec::new();
    // a .res file opens with an empty entry
    entry(&mut res, 0, 0, &[]);

    let mut group = Vec::new();
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&count.to_le_bytes());

    for i in 0..count {
        let at = 6 + 16 * i as usize;
        let dims = ico.get(at..at + 4)?; // width, height, colors, reserved
        let bits = u16_at(ico, at + 6)?;
        let size = u32_at(ico, at + 8)?;
        let offset = u32_at(ico, at + 12)? as usize;
        let image = ico.get(offset..offset + size as usize)?;
        let id = i + 1;
        entry(&mut res, RT_ICON, id, image);

        group.extend_from_slice(dims);
        group.extend_from_slice(&1u16.to_le_bytes()); // planes
        group.extend_from_slice(&bits.to_le_bytes());
        group.extend_from_slice(&size.to_le_bytes());
        group.extend_from_slice(&id.to_le_bytes());
    }
    entry(&mut res, RT_GROUP_ICON, GROUP_ID, &group);
    Some(res)
}

/// One RESOURCEHEADER with ordinal type and name, then the data padded to 4 bytes.
fn entry(res: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    let header_size = 32u32;
    res.extend_from_slice(&(data.len() as u32).to_le_bytes());
    res.extend_from_slice(&header_size.to_le_bytes());
    for ordinal in [kind, name] {
        res.extend_from_slice(&0xFFFFu16.to_le_bytes());
        res.extend_from_slice(&ordinal.to_le_bytes());
    }
    res.extend_from_slice(&0u32.to_le_bytes()); // data version
    let flags = if kind == 0 {
        0
    } else {
        MOVEABLE_PURE_DISCARDABLE
    };
    res.extend_from_slice(&flags.to_le_bytes());
    res.extend_from_slice(&LANG_NEUTRAL.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes()); // version
    res.extend_from_slice(&0u32.to_le_bytes()); // characteristics
    res.extend_from_slice(data);
    res.resize(res.len().next_multiple_of(4), 0);
}
