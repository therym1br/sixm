//! A resource's own pictures as map icons (`map.icon`), on the pause map
//! and the minimap as the game's own are.
//!
//! The map draws a blip's icon from the picture its sprite names in the
//! game's `blips` texture dictionary: a 64 x 64 BC7 cut-out, of which only
//! the shape (alpha) is used; the blip's style gives the colour (the game's
//! own car icon, shown for its food places, comes out in the food style's
//! dark grey). The game cannot be given a new sprite, so a resource's
//! picture takes the place of one of [`SPARE`], sprites the dictionary has
//! and the map does not show in this mode, and `map.marks` names that
//! sprite. The game's own picture is kept and put back when the resource
//! stops or lets the icon go. Ours are put in again if the game loads the
//! dictionary again (each [`tick`] looks).

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The dictionary the map's icons come from.
const DICTIONARY: &str = "blips";
/// Sprites `blips` has that the map does not show in multiplayer (the
/// story's temperament faces, a debug overlay and an arcade game's arrow):
/// one each for a resource's own pictures, at most this many in all.
///
/// Only sprites seen drawing a replaced picture on the pause map are listed
/// (checked in the game, 18 Dec 2026). Six more of the dictionary's
/// temperament faces (`positive`, `small_positive`, `very_positive`,
/// `negative`, `very_negative`, `inc_irredeemable`) took a picture without
/// error but were not drawn, so they are left out.
pub(crate) const SPARE: [&str; 10] = [
    "blip_emoji_temperament_01",
    "blip_emoji_temperament_02",
    "blip_emoji_temperament_03",
    "blip_emoji_temperament_04",
    "blip_emoji_temperament_05",
    "blip_emoji_temperament_irredeemable",
    "blip_emoji_temperament_crack_01",
    "blip_emoji_temperament_crack_02",
    "blip_overlay_debug",
    "blip_arcade_survivor_player_arrow",
];
/// The side of the game's map icons.
const SIDE: usize = 64;
/// DXGI_FORMAT_BC7_UNORM, and the description byte the game's icons have.
const BC7: u8 = 0x62;
const ICON_BYTE: u8 = 0x05;
/// How often the pictures are checked against the game's dictionary.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// One resource's picture in one spare sprite.
struct Entry {
    owner: String,
    name: String,
    spare: usize,
    /// Original PNG, retained to make repeated registrations idempotent.
    png: Vec<u8>,
    /// The 64 x 64 BC7 picture.
    data: Vec<u8>,
    /// Where it is in the game's dictionary, the texture it took the place
    /// of, and ours there.
    put: Option<(crate::game_picture::Place, usize, usize)>,
    /// Why it could not be put in, logged once.
    said: Option<String>,
}

struct Icons {
    list: Vec<Entry>,
    looked: Option<Instant>,
}

static ICONS: Mutex<Icons> = Mutex::new(Icons {
    list: Vec::new(),
    looked: None,
});

fn icons() -> std::sync::MutexGuard<'static, Icons> {
    ICONS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A map icon's name as a resource gives it: 1 to 32 letters, digits, `_`
/// or `-`.
pub(crate) fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 32
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err("a map icon's name is 1 to 32 letters, digits, _ or -".into());
    }
    Ok(())
}

/// The sprite `map.marks` names for spare `i`, as its `icon`.
pub(crate) fn sprite_of(i: usize) -> String {
    format!("0x{:08X}", crate::script_markers::joaat(SPARE[i]))
}

/// A PNG's RGBA as the game's map icon: its shape only (alpha; the colour
/// is white, the style tints it), 64 x 64, in BC7.
pub(crate) fn cut_out(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut white = rgba.to_vec();
    for p in white.chunks_exact_mut(4) {
        p[..3].copy_from_slice(&[255, 255, 255]);
    }
    let small = crate::bc7::resize(width as usize, height as usize, &white, SIDE, SIDE);
    crate::bc7::encode(SIDE, SIDE, &small)
}

/// The spare sprite for `owner`'s icon `name`: the one it has, else the
/// first nobody has. None: all are taken.
fn spare_for(list: &[(&str, &str, usize)], owner: &str, name: &str) -> Option<usize> {
    if let Some(e) = list.iter().find(|e| e.0 == owner && e.1 == name) {
        return Some(e.2);
    }
    (0..SPARE.len()).find(|i| !list.iter().any(|e| e.2 == *i))
}

/// `map.icon(name, png)`: `owner`'s picture as the map icon `name`; Ok: the
/// sprite to give `map.marks` as `icon`. Registering the same PNG again keeps the sprite.
pub(crate) fn set(owner: &str, name: &str, png: &[u8]) -> Result<String, String> {
    check_name(name)?;
    {
        let icons = icons();
        if let Some(e) = icons
            .list
            .iter()
            .find(|e| e.owner == owner && e.name == name)
        {
            return if e.png == png {
                Ok(sprite_of(e.spare))
            } else {
                Err("remove the old icon before changing its PNG".into())
            };
        }
    }
    if png.len() > 300 * 1024 {
        return Err("a map icon is at most 300 KiB".into());
    }
    // Pixel count from the header, before anything is decoded.
    let (w, h) = png_size(png)?;
    if w > 256 || h > 256 {
        return Err(format!("a map icon is at most 256 x 256, not {w} x {h}"));
    }
    let (w, h, rgba) = crate::game_picture::decode_png(png)?;
    let mut icons = icons();
    if !icons
        .list
        .iter()
        .any(|e| e.owner == owner && e.name == name)
        && icons.list.iter().filter(|e| e.owner == owner).count() >= 8
    {
        return Err("a resource may use at most 8 map icons".into());
    }
    let data = cut_out(w, h, &rgba);
    let taken: Vec<(&str, &str, usize)> = icons
        .list
        .iter()
        .map(|e| (e.owner.as_str(), e.name.as_str(), e.spare))
        .collect();
    let spare = spare_for(&taken, owner, name)
        .ok_or(format!("all {} map icons are in use", SPARE.len()))?;
    // `spare_for` gives a free sprite here: this owner and name had none
    // (that case returned above).
    icons.list.push(Entry {
        owner: owner.into(),
        name: name.into(),
        spare,
        png: png.to_vec(),
        data,
        put: None,
        said: None,
    });
    icons.looked = None;
    Ok(sprite_of(spare))
}

/// A PNG's width and height, read from its header only.
fn png_size(png: &[u8]) -> Result<(u32, u32), String> {
    let r = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .map_err(|e| format!("not a PNG: {e}"))?;
    Ok((r.info().width, r.info().height))
}

/// Use the mark kind's built-in sprite until the texture is installed, or if
/// the game rejected it. A later tick can restore the custom sprite.
pub(crate) fn resolve(marks: &mut [crate::race::Mark]) {
    let icons = icons();
    for mark in marks {
        if let Some(sprite) = mark.icon {
            if icons
                .list
                .iter()
                .any(|e| crate::script_markers::joaat(SPARE[e.spare]) == sprite && e.put.is_none())
            {
                mark.icon = None;
            }
        }
    }
}

/// `map.icon(name, nil)`: the game's own picture back in that sprite.
pub(crate) fn remove(owner: &str, name: &str) {
    let gone: Vec<Entry> = {
        let mut icons = icons();
        let (gone, kept) = std::mem::take(&mut icons.list)
            .into_iter()
            .partition(|e| e.owner == owner && e.name == name);
        icons.list = kept;
        gone
    };
    put_back(gone);
}

/// Everything `owner` put on the map, as it stops.
pub(crate) fn release(owner: &str) {
    let gone: Vec<Entry> = {
        let mut icons = icons();
        let (gone, kept) = std::mem::take(&mut icons.list)
            .into_iter()
            .partition(|e| e.owner == owner);
        icons.list = kept;
        gone
    };
    put_back(gone);
}

/// Every resource's, as they all stop.
pub(crate) fn release_all() {
    let gone = std::mem::take(&mut icons().list);
    put_back(gone);
}

fn put_back(gone: Vec<Entry>) {
    for e in gone {
        if let Some((place, old, ours)) = e.put {
            if ours != 0 {
                crate::game_picture::put_back(DICTIONARY, place, ours, old);
            }
        }
    }
}

/// Puts each picture in where it is not (yet, or since the game loaded the
/// dictionary again), twice a second at most.
pub(crate) fn tick(m: &crate::Mod) {
    let mut icons = icons();
    if icons.list.is_empty() || icons.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
        return;
    }
    icons.looked = Some(Instant::now());
    for e in &mut icons.list {
        let hash = crate::script_markers::joaat(SPARE[e.spare]);
        let ours = e.put.map_or(0, |p| p.2);
        match crate::game_picture::keep_ours(
            DICTIONARY,
            hash,
            ours,
            SIDE as u32,
            SIDE as u32,
            BC7,
            ICON_BYTE,
            &e.data,
        ) {
            Ok(None) => {}
            Ok(Some((place, old, new))) => {
                // The game's own picture is what we first took out of this
                // dictionary: a picture of ours replaced is not put back.
                let game = match e.put {
                    Some((p, first, _)) if p.dictionary == place.dictionary => first,
                    _ => old,
                };
                e.put = Some((place, game, new));
                e.said = None;
                m.log(&format!(
                    "map icon {} of {} is on the map as {}",
                    e.name, e.owner, SPARE[e.spare]
                ));
            }
            Err(why) => {
                if e.said.as_deref() != Some(why.as_str()) {
                    m.log(&format!(
                        "map icon {} of {} not on the map yet: {why}",
                        e.name, e.owner
                    ));
                    e.said = Some(why);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked() {
        assert!(check_name("car_meet").is_ok());
        assert!(check_name("a-1").is_ok());
        assert!(check_name("").is_err());
        assert!(check_name("has space").is_err());
        assert!(check_name(&"x".repeat(33)).is_err());
    }

    #[test]
    fn spares_are_kept_and_shared_out() {
        let list = [("a", "one", 0), ("b", "one", 1)];
        assert_eq!(
            spare_for(&list, "a", "one"),
            Some(0),
            "the same icon keeps its sprite"
        );
        assert_eq!(
            spare_for(&list, "a", "two"),
            Some(2),
            "a new one takes the first free"
        );
        let full: Vec<(&str, &str, usize)> = (0..SPARE.len()).map(|i| ("a", "x", i)).collect();
        assert_eq!(spare_for(&full, "b", "y"), None);
    }

    #[test]
    fn spares_are_distinct_sprites() {
        let mut hashes: Vec<String> = (0..SPARE.len()).map(sprite_of).collect();
        hashes.sort();
        hashes.dedup();
        assert_eq!(hashes.len(), SPARE.len());
        assert_eq!(
            sprite_of(0),
            "0x21E7915E",
            "blip_emoji_temperament_01, as seen in the game"
        );
    }

    #[test]
    fn a_cut_out_is_one_64_square_of_bc7() {
        let rgba: Vec<u8> = (0..128 * 128)
            .flat_map(|i| {
                if i % 2 == 0 {
                    [10, 200, 30, 255]
                } else {
                    [0, 0, 0, 0]
                }
            })
            .collect();
        assert_eq!(cut_out(128, 128, &rgba).len(), 16 * 16 * 16);
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            writer
                .write_image_data(&vec![255; (w * h * 4) as usize])
                .unwrap();
        }
        out
    }

    #[test]
    fn rejects_invalid_and_oversized_pngs() {
        assert!(set("validation-test", "a", b"not a png").is_err());
        assert!(set("validation-test", "a", &vec![0; 300 * 1024 + 1]).is_err());
        assert!(set("validation-test", "a", &png(257, 1)).is_err());
        assert_eq!(png_size(&png(3, 2)).unwrap(), (3, 2));
        assert!(
            set("validation-test", "a", &png(300, 300)).is_err(),
            "over 256 a side is refused by the header"
        );
    }

    #[test]
    fn registration_is_bounded_and_falls_back_until_installed() {
        let image = png(1, 1);
        let owner = "limit-test";
        for i in 0..8 {
            let name = format!("icon{i}");
            let sprite = set(owner, &name, &image).unwrap();
            assert_eq!(set(owner, &name, &image).unwrap(), sprite);
        }
        assert!(set(owner, "ninth", &image).is_err());
        assert!(set(owner, "icon0", &png(2, 2)).is_err());
        let sprite = set(owner, "icon0", &image).unwrap();
        let mut marks = vec![crate::race::mark(1., 2., 3., "place", None, Some(&sprite)).unwrap()];
        resolve(&mut marks);
        assert_eq!(
            marks[0].icon, None,
            "built-in kind while texture is unavailable"
        );
        remove(owner, "icon0");
        assert!(set(owner, "ninth", &image).is_ok());
        release(owner);
    }
}
