//! Client-only mob art. All bytes come from a single bounded, content-deduplicated
//! archive. Only the active pack gets GPU textures. Never perform I/O in a match.
use super::{GameTextures, MobAtlas};
use flate2::Crc;
use macroquad::prelude::*;
use serde::Deserialize;
use std::io::Read;

const ARCHIVE: &str = "assets/mob_packs.bin";
const MAX_BYTES: usize = 32 << 20;
const N: usize = 21;
const TIERS: [u8; N] = [
    1, 2, 2, 2, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
];

// Offset in the blob section, length, CRC-32. Paths never come from this file.
#[derive(Clone, Copy, Deserialize)]
struct Blob(usize, usize, u32);

#[derive(Deserialize)]
struct Pack {
    version: u8,
    frames: [Blob; N],
    #[serde(default)]
    portraits: [Option<Blob>; N],
    #[serde(default)]
    hurt: [Option<Blob>; N],
}

#[derive(Default)]
pub(super) struct Catalog {
    bytes: Vec<u8>,
    records: Vec<Pack>,
    warning: Option<String>,
    selected: u8, // 0 follows the newest available release
    active: u8,   // 0 is the built-in fallback, never a historical alias
}

fn crc(bytes: &[u8]) -> u32 {
    let mut crc = Crc::new();
    crc.update(bytes);
    crc.sum()
}

impl Blob {
    fn png(self, data: &[u8]) -> Option<&[u8]> {
        let Self(offset, len, check) = self;
        if !(33..=1_048_576).contains(&len) {
            return None;
        }
        let bytes = data.get(offset..offset.checked_add(len)?)?;
        let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        (bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
            && (1..=256).contains(&width)
            && (1..=256).contains(&height)
            && crc(bytes) == check)
            .then_some(bytes)
    }

    fn image(self, data: &[u8]) -> Option<Image> {
        Image::from_file_with_format(self.png(data)?, None).ok()
    }
}

impl Pack {
    fn intact(&self, data: &[u8]) -> bool {
        self.frames
            .iter()
            .chain(self.portraits.iter().flatten())
            .chain(self.hurt.iter().flatten())
            .all(|b| b.png(data).is_some())
    }

    // Stage CPU images and a complete atlas before replacing any live references.
    fn prepare(&self, data: &[u8]) -> Option<(MobAtlas, Vec<Texture2D>)> {
        let mut tiles = Vec::with_capacity(N * 2);
        let mut portraits = Vec::with_capacity(N);
        for (index, tier) in TIERS.into_iter().enumerate() {
            let image = self.frames[index].image(data)?;
            let texture = match self.portraits[index] {
                Some(p) => Texture2D::from_image(&p.image(data)?),
                None => Texture2D::from_image(&image),
            };
            texture.set_filter(FilterMode::Nearest);
            portraits.push(texture);
            tiles.push((tier, image));
            if let Some(pose) = self.hurt[index] {
                tiles.push((18 + tier, pose.image(data)?));
            }
        }
        Some((MobAtlas::build(tiles)?, portraits))
    }
}

impl Catalog {
    pub(super) fn open() -> Self {
        let mut raw = Vec::new();
        let load = std::fs::File::open(ARCHIVE)
            .and_then(|file| file.take((MAX_BYTES + 1) as u64).read_to_end(&mut raw));
        match load.ok().and_then(|_| Self::parse(raw)) {
            Some(catalog) => catalog,
            None => {
                eprintln!("{ARCHIVE}: missing or invalid; using built-in sprites.");
                Self {
                    warning: Some("Архив недоступен. Включён базовый набор.".into()),
                    ..Self::default()
                }
            }
        }
    }

    fn parse(mut bytes: Vec<u8>) -> Option<Self> {
        if !(16..=MAX_BYTES).contains(&bytes.len()) || !bytes.starts_with(b"MOBSET01") {
            return None;
        }
        let size = u32::from_le_bytes(bytes[8..12].try_into().ok()?) as usize;
        let check = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
        let header = bytes.get(16..16usize.checked_add(size)?)?;
        if size > 262_144 || crc(header) != check {
            return None;
        }
        let mut records: Vec<Pack> = serde_json::from_slice(header).ok()?;
        bytes.drain(..16 + size);
        if records.first()?.version == 0 || !records.windows(2).all(|p| p[0].version < p[1].version)
        {
            return None;
        }
        let mut warning = None;
        records.retain(|pack| {
            if pack.intact(&bytes) {
                true
            } else {
                eprintln!("{ARCHIVE}: invalid v{} skipped", pack.version);
                warning = Some("Повреждённые наборы скрыты".to_string());
                false
            }
        });
        records.last()?;
        Some(Self {
            bytes,
            records,
            warning,
            selected: 0,
            active: 0,
        })
    }

    fn resolve(&self, requested: u8) -> Option<usize> {
        if requested == 0 {
            self.records.len().checked_sub(1)
        } else {
            self.records.iter().position(|p| p.version == requested)
        }
    }

    fn next(&self, previous: bool) -> u8 {
        let len = self.records.len() + 1;
        let i = self
            .records
            .iter()
            .position(|p| p.version == self.selected)
            .map_or(0, |i| i + 1);
        let index = (i + if previous { len - 1 } else { 1 }) % len;
        if index == 0 {
            0
        } else {
            self.records[index - 1].version
        }
    }
}

impl GameTextures {
    pub(crate) fn mob_pack_version(&self) -> u8 {
        self.packs.active
    }

    pub(crate) fn mob_pack_selection(&self) -> u8 {
        self.packs.selected
    }

    pub(crate) fn mob_pack_warning(&self) -> Option<&str> {
        self.packs.warning.as_deref()
    }

    pub(crate) fn cycle_mob_pack(&mut self, previous: bool) -> bool {
        let next = self.packs.next(previous);
        self.activate_mob_pack(next)
    }

    pub(super) fn activate_mob_pack(&mut self, mut requested: u8) -> bool {
        let before = self.packs.selected;
        if requested != 0
            && self.packs.resolve(requested).is_none()
            && !self.packs.records.is_empty()
        {
            eprintln!("Mob pack v{requested} unavailable; using latest.");
            self.packs.warning = Some(format!("v{requested} недоступна. Выбрана последняя."));
            requested = 0;
        }
        while let Some(index) = self.packs.resolve(requested) {
            let pack = &self.packs.records[index];
            let version = pack.version;
            if version != self.packs.active {
                let Some((atlas, portraits)) = pack.prepare(&self.packs.bytes) else {
                    eprintln!("Mob pack v{version}: failed to stage; skipping.");
                    self.packs.records.remove(index);
                    self.packs.warning = Some(format!("Ошибка чтения v{version}. Набор скрыт."));
                    requested = 0;
                    continue;
                };
                let mut textures = portraits.into_iter();
                self.mob_atlas = Some(atlas);
                self.skeleton = textures.next();
                self.hound_frames = textures.by_ref().take(4).collect();
                self.cultist = textures.next();
                self.golem = textures.next();
                self.kamikaze = textures.next();
                self.shadow_demon = textures.next();
                self.fire_elemental = textures.next();
                self.bringer_death = textures.next();
                self.mob_tier09 = textures.next();
                self.mob_tier10 = textures.next();
                self.mob_tier11 = textures.next();
                self.mob_tier12 = textures.next();
                self.mob_tier13 = textures.next();
                self.mob_tier14 = textures.next();
                self.mob_tier15 = textures.next();
                self.mob_tier16 = textures.next();
                self.hero_void_lord = textures.next();
                self.hero_inferno_archdemon = textures.next();
                debug_assert!(textures.next().is_none());
                self.packs.active = version;
            }
            self.packs.selected = requested;
            return requested != before;
        }
        false
    }

    pub(crate) fn arena_mob_hurt_sprite(
        &self,
        tier: u8,
        frame: usize,
    ) -> Option<(&Texture2D, Option<Rect>)> {
        let atlas = self.mob_atlas.as_ref()?;
        let frames = atlas.hurt.get(usize::from(tier.checked_sub(1)?))?;
        if frames.is_empty() {
            return None;
        }
        Some((&atlas.texture, Some(frames[frame % frames.len()])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        std::fs::read(ARCHIVE).expect("Run in game root")
    }

    #[test]
    fn archive_decodes_every_frame_and_optional_pose() {
        let catalog = Catalog::parse(sample()).unwrap();
        assert!(catalog.warning.is_none());
        assert!(catalog.records.len() >= 8);
        for pack in &catalog.records {
            for image in pack
                .frames
                .iter()
                .chain(pack.hurt.iter().flatten())
                .chain(pack.portraits.iter().flatten())
            {
                assert!(image.image(&catalog.bytes).is_some(), "v{}", pack.version);
            }
        }
    }

    #[test]
    fn follows_latest_and_cycles_across_real_versions() {
        let mut c = Catalog::parse(sample()).unwrap();
        let latest = c.records.last().unwrap().version;
        assert_eq!(c.records[c.resolve(0).unwrap()].version, latest);
        assert_eq!(c.next(true), latest);
        c.selected = c.next(false);
        assert_eq!(c.selected, 1);
        c.selected = c.next(false);
        assert_eq!(c.selected, 2);
        c.selected = c.next(true);
        assert_eq!(c.selected, 1);
        assert_eq!(c.next(true), 0);
        assert_eq!(c.resolve(254), None);
    }

    #[test]
    fn broken_index_rejected_bad_pack_filtered() {
        let mut bad_index = sample();
        bad_index[17] ^= 1;
        assert!(Catalog::parse(bad_index).is_none());
        assert!(Catalog::parse(vec![0; 4]).is_none());
        let mut damaged = sample();
        let c = Catalog::parse(damaged.clone()).unwrap();
        let offset = damaged.len() - c.bytes.len() + c.records.last().unwrap().frames[0].0;
        damaged[offset] ^= 1;
        let partial = Catalog::parse(damaged).unwrap();
        assert!(partial.warning.is_some());
        assert_ne!(
            partial.records.last().unwrap().version,
            c.records.last().unwrap().version
        );
        assert!(partial.resolve(1).is_some());
    }
}
