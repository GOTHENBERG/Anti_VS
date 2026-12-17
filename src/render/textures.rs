use macroquad::prelude::*;
use crate::ecs::components::combat::DamageType;
use crate::ecs::components::inventory::{PassiveType, WeaponType};

mod packs;

pub struct GameTextures {
    pub(crate) pool: Texture2D,
    packs: packs::Catalog,
    mob_atlas: Option<MobAtlas>,
    // Mobs
    pub skeleton: Option<Texture2D>,
    pub hound_frames: Vec<Texture2D>,
    pub cultist: Option<Texture2D>,
    pub golem: Option<Texture2D>,
    pub kamikaze: Option<Texture2D>,
    pub shadow_demon: Option<Texture2D>,
    pub fire_elemental: Option<Texture2D>,
    pub bringer_death: Option<Texture2D>,
    // Page 2 Mobs (Tiers 9 to 16)
    pub mob_tier09: Option<Texture2D>,
    pub mob_tier10: Option<Texture2D>,
    pub mob_tier11: Option<Texture2D>,
    pub mob_tier12: Option<Texture2D>,
    pub mob_tier13: Option<Texture2D>,
    pub mob_tier14: Option<Texture2D>,
    pub mob_tier15: Option<Texture2D>,
    pub mob_tier16: Option<Texture2D>,
    // Hero Titans (Tiers 17 & 18)
    pub hero_void_lord: Option<Texture2D>,
    pub hero_inferno_archdemon: Option<Texture2D>,

    // Boss (Knight)
    pub knight_idle: Vec<Texture2D>,
    pub knight_walk: Vec<Texture2D>,
    pub(crate) knight_light: Option<Texture2D>,

    // Structures & Items
    pub altar: Option<Texture2D>,
    pub lodges: Option<Texture2D>,
    pub walnut: Option<Texture2D>,
    pub wall: Option<Texture2D>,
    pub obelisk_dormant: Option<Texture2D>,
    pub obelisk_active: Option<Texture2D>,
    pub soul_crystal: Option<Texture2D>,
    pub soul_ethereal: Option<Texture2D>,
    pub soul_ethereal_sm: Option<Texture2D>,
    pub chest: Option<Texture2D>,

    // Environment
    pub floor_stone: Option<Texture2D>,
    pub wall_brick: Option<Texture2D>,
    pub floor_dungeon_plain: Option<Texture2D>,
    pub floor_dungeon_cracked: Option<Texture2D>,
    pub floor_dungeon_blood: Option<Texture2D>,
    pub floor_dungeon_runic: Option<Texture2D>,

    // Projectiles
    pub proj_wind: Option<Texture2D>,
    pub proj_fire: Option<Texture2D>,
    pub proj_magic: Option<Texture2D>,
    pub proj_holy: Option<Texture2D>,
    pub proj_ice: Option<Texture2D>,
    pub proj_poison: Option<Texture2D>,
    pub proj_axe: Option<Texture2D>,
    pub proj_arrow: Option<Texture2D>,
    pub proj_lightning: Option<Texture2D>,
    pub proj_dagger: Option<Texture2D>,
    pub proj_scythe: Option<Texture2D>,

    // Equipment & Ability Icons
    pub icon_sword: Option<Texture2D>,
    pub icon_shield: Option<Texture2D>,
    pub icon_wand: Option<Texture2D>,
    pub icon_ax: Option<Texture2D>,
    pub icon_bow: Option<Texture2D>,
    pub icon_glove: Option<Texture2D>,
    pub icon_armor: Option<Texture2D>,
    pub icon_elixir: Option<Texture2D>,
    pub icon_book: Option<Texture2D>,
    pub icon_ring: Option<Texture2D>,
    pub icon_bottle: Option<Texture2D>,
    pub icon_chest: Option<Texture2D>,
    pub icon_hourglass: Option<Texture2D>,
    pub icon_jewel: Option<Texture2D>,
    pub icon_fire_aura: Option<Texture2D>,
    pub icon_holy_hammer: Option<Texture2D>,
    pub icon_ice_shards: Option<Texture2D>,
    pub icon_thunder: Option<Texture2D>,
    pub icon_blood_daggers: Option<Texture2D>,
    pub icon_giant_heart: Option<Texture2D>,
    pub icon_crimson_heartstone: Option<Texture2D>,
    pub icon_eagle_scope: Option<Texture2D>,
    pub icon_magnet_sphere: Option<Texture2D>,
    pub icon_corrosive_flask: Option<Texture2D>,
    pub icon_singularity: Option<Texture2D>,
    pub icon_chain_frost: Option<Texture2D>,
    pub icon_brimstone: Option<Texture2D>,
    pub icon_missiles: Option<Texture2D>,
    pub icon_tesla_coil: Option<Texture2D>,
    pub icon_fortune_coin: Option<Texture2D>,
    pub icon_prismatic: Option<Texture2D>,
    pub icon_aegis: Option<Texture2D>,
    // New Weapons & Legendary Relics Icons
    pub icon_aegis_orbiters: Option<Texture2D>,
    pub icon_elder_mage_shard: Option<Texture2D>,
    pub icon_blessed_core: Option<Texture2D>,
    pub icon_calamity_mortar: Option<Texture2D>,
    pub icon_chain_lightning: Option<Texture2D>,
    pub icon_falling_luminary: Option<Texture2D>,
    pub icon_cinder_heart: Option<Texture2D>,
    pub icon_colossal_eye: Option<Texture2D>,
    pub icon_divine_bell: Option<Texture2D>,
    pub icon_doomed_blade: Option<Texture2D>,
    pub icon_fate_weaver: Option<Texture2D>,
    pub icon_halo_radiance: Option<Texture2D>,
    pub icon_revival_phylactery: Option<Texture2D>,
    pub icon_occult_prism: Option<Texture2D>,
    pub icon_resonant_strings: Option<Texture2D>,
    pub icon_solar_relic: Option<Texture2D>,
    pub icon_soul_phantoms: Option<Texture2D>,
    pub icon_spectral_jar: Option<Texture2D>,
    pub icon_stormhammer_core: Option<Texture2D>,
    pub icon_void_rift: Option<Texture2D>,
    pub icon_faith_boomerang: Option<Texture2D>,
    pub icon_cursed_chalice: Option<Texture2D>,
    pub icon_astral_cloak: Option<Texture2D>,
    // Новые яркие цельные иконки оружия и пассивок (взамен прозрачных)
    pub icon_wind_blade: Option<Texture2D>,
    pub icon_arcane_scepter: Option<Texture2D>,
    pub icon_poison_orbs: Option<Texture2D>,
    pub icon_executioner_axe: Option<Texture2D>,
    pub icon_celestial_bow: Option<Texture2D>,
    pub icon_speed_gloves: Option<Texture2D>,
    pub icon_cooldown_tome: Option<Texture2D>,
    pub icon_light_armor: Option<Texture2D>,
    pub icon_frost_ring: Option<Texture2D>,
    pub icon_chrono_hourglass: Option<Texture2D>,
    pub icon_spore_mushroom: Option<Texture2D>,
    // Уникальные иконки для всех первых 10 эволюций
    pub icon_evo_blade_squall: Option<Texture2D>,
    pub icon_evo_nether_blaze: Option<Texture2D>,
    pub icon_evo_death_ray: Option<Texture2D>,
    pub icon_evo_light_bastion: Option<Texture2D>,
    pub icon_evo_blizzard_storm: Option<Texture2D>,
    pub icon_evo_toxic_pestilence: Option<Texture2D>,
    pub icon_evo_whirlwind_cleaver: Option<Texture2D>,
    pub icon_evo_starfall_barrage: Option<Texture2D>,
    pub icon_evo_thunderstorm_wrath: Option<Texture2D>,
    pub icon_evo_blood_harvest: Option<Texture2D>,
}

/// Only arena mobs and their shadow share this nearest-filtered atlas.
/// UI and the other sprite families keep their original texture filters.
struct MobAtlas {
    texture: Texture2D,
    silhouette: Texture2D,
    frames: [Vec<Rect>; 18],
    hurt: [Vec<Rect>; 18],
    shadow: Rect,
}

impl MobAtlas {
    fn build(mut images: Vec<(u8, Image)>) -> Option<Self> {
        if images.is_empty() {
            return None;
        }

        // Drawing the shadow with the same texture avoids breaking the sprite batch.
        const SHADOW_SIZE: u16 = 48;
        let mut shadow_image = Image::gen_image_color(SHADOW_SIZE, SHADOW_SIZE, BLANK);
        for y in 0..u32::from(SHADOW_SIZE) {
            for x in 0..u32::from(SHADOW_SIZE) {
                let delta = (vec2(x as f32, y as f32) + Vec2::splat(0.5))
                    * (2.0 / f32::from(SHADOW_SIZE)) - Vec2::ONE;
                let alpha = ((1.0 - delta.length()) * 24.0).clamp(0.0, 1.0);
                shadow_image.set_pixel(x, y, Color::new(1.0, 1.0, 1.0, alpha));
            }
        }
        images.push((0, shadow_image));

        let tile_w = images.iter().map(|(_, image)| usize::from(image.width)).max()? + 2;
        let tile_h = images.iter().map(|(_, image)| usize::from(image.height)).max()? + 2;
        // 43 entries (21 + 21 optional hurt poses + shadow) fit in a 7 × 7 grid.
        let cols = images.len().min(if images.len() > 42 { 7 } else { 6 });
        let width = tile_w * cols;
        let height = tile_h * images.len().div_ceil(cols);
        if width > 2048 || height > 2048 {
            return None;
        }
        let mut atlas = Image::gen_image_color(width as u16, height as u16, BLANK);
        let mut frames: [Vec<Rect>; 18] = std::array::from_fn(|_| Vec::new());
        let mut hurt: [Vec<Rect>; 18] = std::array::from_fn(|_| Vec::new());
        let mut shadow = Rect::default();
        for (index, (tier, image)) in images.into_iter().enumerate() {
            let x = index % cols * tile_w + 1;
            let y = index / cols * tile_h + 1;
            let source_w = usize::from(image.width) * 4;
            for (row, source) in image.bytes.chunks_exact(source_w).enumerate() {
                let start = ((y + row) * width + x) * 4;
                atlas.bytes[start..start + source_w].copy_from_slice(source);
            }
            let rect = Rect::new(x as f32, y as f32, f32::from(image.width), f32::from(image.height));
            if tier == 0 {
                shadow = rect;
            } else if tier > 18 {
                hurt[usize::from(tier - 19)].push(rect);
            } else {
                frames[usize::from(tier - 1)].push(rect);
            }
        }

        let texture = Texture2D::from_image(&atlas);
        texture.set_filter(FilterMode::Nearest);
        // Reuse all UVs. Only actors in the short contact beat sample this mask.
        for pixel in atlas.bytes.chunks_exact_mut(4) {
            pixel[..3].fill(255);
        }
        let silhouette = Texture2D::from_image(&atlas);
        silhouette.set_filter(FilterMode::Nearest);
        Some(Self { texture, silhouette, frames, hurt, shadow })
    }
}

async fn load_filtered(path: &str, filter: FilterMode) -> Option<Texture2D> {
    if let Ok(tex) = load_texture(path).await {
        tex.set_filter(filter);
        Some(tex)
    } else {
        None
    }
}

// The rig uses the first available idle (or walk) plate. Derive ONE warm
// highlight from its original pixels on load: no GPU readback or new assets.
// Retain the eyes, dark linework and transparent gaps even at peak contact.
async fn load_knight(path: &str, light: &mut Option<Texture2D>) -> Option<Texture2D> {
    if light.is_some() {
        return load_filtered(path, FilterMode::Nearest).await;
    }
    let mut image = load_image(path).await.ok()?;
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    for pixel in image.bytes.chunks_exact_mut(4) {
        let a = pixel[3];
        let color = match pixel[0] {
            0..=55 => [0, 0, 0, 0], // ink
            56..=170 => [255, 125, 82, a],
            _ => [255, 235, 176, a],
        };
        pixel.copy_from_slice(&color);
    }
    let mask = Texture2D::from_image(&image);
    mask.set_filter(FilterMode::Nearest);
    *light = Some(mask);
    Some(texture)
}

async fn load_mob(path: &str, tier: u8, atlas_images: &mut Vec<(u8, Image)>) -> Option<Texture2D> {
    let image = load_image(path).await.ok()?;
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    atlas_images.push((tier, image));
    Some(texture)
}

impl GameTextures {
    pub async fn load() -> Self {
        Self::load_with_pack(0).await
    }

    pub async fn load_with_pack(preference: u8) -> Self {
        // Pixel art sprites use Nearest filtering for sharp pixel look
        let p_filter = FilterMode::Nearest;
        // HD icons use Linear filtering for smooth anti-aliased look
        let ui_filter = FilterMode::Linear;

        let mut mob_atlas_images = Vec::with_capacity(21);
        let skeleton = load_mob("assets/sprites/mob_skeleton_white.png", 1, &mut mob_atlas_images).await;

        let mut hound_frames = Vec::new();
        for i in 0..4 {
            if let Some(t) = load_mob(&format!("assets/sprites/mob_hound_{i}.png"), 2, &mut mob_atlas_images).await {
                hound_frames.push(t);
            }
        }

        let cultist = load_mob("assets/sprites/mob_cultist.png", 3, &mut mob_atlas_images).await;
        let golem = load_mob("assets/sprites/mob_golem.png", 4, &mut mob_atlas_images).await;
        let kamikaze = load_mob("assets/sprites/mob_kamikaze.png", 5, &mut mob_atlas_images).await;
        let shadow_demon = load_mob("assets/sprites/mob_shadow_demon.png", 6, &mut mob_atlas_images).await;
        let fire_elemental = load_mob("assets/sprites/mob_fire_elemental.png", 7, &mut mob_atlas_images).await;
        let bringer_death = load_mob("assets/sprites/mob_bringer_death.png", 8, &mut mob_atlas_images).await;

        // Page 2 Mobs (Tiers 9 to 16)
        let mob_tier09 = load_mob("assets/sprites/mob_tier09_dread_phalanx.png", 9, &mut mob_atlas_images).await;
        let mob_tier10 = load_mob("assets/sprites/mob_tier10_hellhound.png", 10, &mut mob_atlas_images).await;
        let mob_tier11 = load_mob("assets/sprites/mob_tier11_void_cultist.png", 11, &mut mob_atlas_images).await;
        let mob_tier12 = load_mob("assets/sprites/mob_tier12_obsidian_colossus.png", 12, &mut mob_atlas_images).await;
        let mob_tier13 = load_mob("assets/sprites/mob_tier13_nuke_bomber.png", 13, &mut mob_atlas_images).await;
        let mob_tier14 = load_mob("assets/sprites/mob_tier14_shadow_stalker.png", 14, &mut mob_atlas_images).await;
        let mob_tier15 = load_mob("assets/sprites/mob_tier15_solar_archon.png", 15, &mut mob_atlas_images).await;
        let mob_tier16 = load_mob("assets/sprites/mob_tier16_avatar_oblivion.png", 16, &mut mob_atlas_images).await;
        let hero_void_lord = load_mob("assets/sprites/mob_tier17_void_lord.png", 17, &mut mob_atlas_images).await;
        let hero_inferno_archdemon = load_mob("assets/sprites/mob_tier18_inferno_archdemon.png", 18, &mut mob_atlas_images).await;
        let mob_atlas = MobAtlas::build(mob_atlas_images);

        let mut knight_light = None;
        let mut knight_idle = Vec::new();
        for i in 0..4 {
            if let Some(t) = load_knight(&format!("assets/sprites/knight_idle_{i}.png"), &mut knight_light).await {
                knight_idle.push(t);
            }
        }

        let mut knight_walk = Vec::new();
        for i in 0..4 {
            if let Some(t) = load_knight(&format!("assets/sprites/knight_walk_{i}.png"), &mut knight_light).await {
                knight_walk.push(t);
            }
        }

        let lodges = load_filtered("assets/sprites/noir_lodges.png", p_filter).await
            .filter(|sheet| sheet.width() == 336. && sheet.height() == 540.);
        let walnut = load_filtered("assets/tiles/noir_walnut.png", p_filter).await
            .filter(|sheet| sheet.width() == 1676. && sheet.height() == 198.);
        let altar = load_filtered("assets/sprites/structure_altar.png", p_filter).await;
        let wall = load_filtered("assets/sprites/structure_wall.png", p_filter).await;
        let obelisk_dormant = load_filtered("assets/sprites/structure_obelisk.png", p_filter).await;
        let obelisk_active = load_filtered("assets/sprites/structure_obelisk_active.png", p_filter).await;
        let soul_crystal = load_filtered("assets/sprites/crystal_soul.png", p_filter).await;
        let soul_ethereal = load_filtered("assets/sprites/soul_ethereal.png", ui_filter).await;
        let soul_ethereal_sm = load_filtered("assets/sprites/soul_ethereal_sm.png", ui_filter).await;
        let chest = load_filtered("assets/sprites/item_chest.png", p_filter).await;

        let floor_stone = load_filtered("assets/tiles/floor_stone.png", p_filter).await;
        let wall_brick = load_filtered("assets/tiles/wall_brick.png", p_filter).await;
        let floor_dungeon_plain = load_filtered("assets/tiles/floor_dungeon_plain.png", p_filter).await;
        let floor_dungeon_cracked = load_filtered("assets/tiles/floor_dungeon_cracked.png", p_filter).await;
        let floor_dungeon_blood = load_filtered("assets/tiles/floor_dungeon_blood.png", p_filter).await;
        let floor_dungeon_runic = load_filtered("assets/tiles/floor_dungeon_runic.png", p_filter).await;

        let proj_wind = load_filtered("assets/sprites/proj_wind.png", p_filter).await;
        let proj_fire = load_filtered("assets/sprites/proj_fire.png", p_filter).await;
        let proj_magic = load_filtered("assets/sprites/proj_magic.png", p_filter).await;
        let proj_holy = load_filtered("assets/sprites/proj_holy.png", p_filter).await;
        let proj_ice = load_filtered("assets/sprites/proj_ice.png", p_filter).await;
        let proj_poison = load_filtered("assets/sprites/proj_poison.png", p_filter).await;
        let proj_axe = load_filtered("assets/sprites/proj_axe.png", p_filter).await;
        let proj_arrow = load_filtered("assets/sprites/proj_arrow.png", p_filter).await;
        let proj_lightning = load_filtered("assets/sprites/proj_lightning.png", p_filter).await;
        let proj_dagger = load_filtered("assets/sprites/proj_dagger.png", p_filter).await;
        let proj_scythe = load_filtered("assets/sprites/proj_scythe.png", p_filter).await;

        let icon_sword = load_filtered("assets/icons/sword_square_transparent.png", ui_filter).await;
        let icon_shield = load_filtered("assets/icons/shield_square_transparent.png", ui_filter).await;
        let icon_wand = load_filtered("assets/icons/wand_square_transparent.png", ui_filter).await;
        let icon_ax = load_filtered("assets/icons/ax_square_transparent.png", ui_filter).await;
        let icon_bow = load_filtered("assets/icons/bow_square_transparent.png", ui_filter).await;
        let icon_glove = load_filtered("assets/icons/glove_1_square_transparent.png", ui_filter).await;
        let icon_armor = load_filtered("assets/icons/armor_1_square_transparent.png", ui_filter).await;
        let icon_elixir = load_filtered("assets/icons/elixir_1_square_transparent.png", ui_filter).await;
        let icon_book = load_filtered("assets/icons/book_square_transparent.png", ui_filter).await;
        let icon_ring = load_filtered("assets/icons/ring_1_square_transparent.png", ui_filter).await;
        let icon_bottle = load_filtered("assets/icons/bottle_square_transparent.png", ui_filter).await;
        let icon_chest = load_filtered("assets/icons/chest_1_square_transparent.png", ui_filter).await;
        let icon_hourglass = load_filtered("assets/icons/hourglass_square_transparent.png", ui_filter).await;
        let icon_jewel = load_filtered("assets/icons/jewel_square_transparent.png", ui_filter).await;
        let icon_fire_aura = load_filtered("assets/icons/icon_fire_aura.png", ui_filter).await;
        let icon_holy_hammer = load_filtered("assets/icons/icon_holy_hammer.png", ui_filter).await;
        let icon_ice_shards = load_filtered("assets/icons/icon_ice_shards.png", ui_filter).await;
        let icon_thunder = load_filtered("assets/icons/icon_thunder.png", ui_filter).await;
        let icon_blood_daggers = load_filtered("assets/icons/icon_blood_daggers.png", ui_filter).await;
        let icon_giant_heart = load_filtered("assets/icons/icon_giant_heart.png", ui_filter).await;
        let icon_crimson_heartstone = load_filtered("assets/icons/icon_blood_stone.png", ui_filter).await;
        let icon_eagle_scope = load_filtered("assets/icons/icon_eagle_scope.png", ui_filter).await;
        let icon_magnet_sphere = load_filtered("assets/icons/icon_magnet_sphere.png", ui_filter).await;
        let icon_corrosive_flask = load_filtered("assets/icons/icon_corrosive_flask.png", ui_filter).await;
        let icon_singularity = load_filtered("assets/icons/icon_singularity.png", ui_filter).await;
        let icon_chain_frost = load_filtered("assets/icons/icon_chain_frost.png", ui_filter).await;
        let icon_brimstone = load_filtered("assets/icons/icon_brimstone.png", ui_filter).await;
        let icon_missiles = load_filtered("assets/icons/icon_missiles.png", ui_filter).await;
        let icon_tesla_coil = load_filtered("assets/icons/icon_tesla_coil.png", ui_filter).await;
        let icon_fortune_coin = load_filtered("assets/icons/icon_clover.png", ui_filter).await;
        let icon_prismatic = load_filtered("assets/icons/icon_prismatic.png", ui_filter).await;
        let icon_aegis = load_filtered("assets/icons/icon_aegis.png", ui_filter).await;

        // New active weapons and legendary relics icons
        let icon_aegis_orbiters = load_filtered("assets/icons/icon_aegis_orbiters.png", ui_filter).await;
        let icon_elder_mage_shard = load_filtered("assets/icons/icon_archmage_shard.png", ui_filter).await;
        let icon_blessed_core = load_filtered("assets/icons/icon_blessed_core.png", ui_filter).await;
        let icon_calamity_mortar = load_filtered("assets/icons/icon_calamity_mortar.png", ui_filter).await;
        let icon_chain_lightning = load_filtered("assets/icons/icon_chain_lightning.png", ui_filter).await;
        let icon_falling_luminary = load_filtered("assets/icons/icon_chaos_meteor.png", ui_filter).await;
        let icon_cinder_heart = load_filtered("assets/icons/icon_cinder_heart.png", ui_filter).await;
        let icon_colossal_eye = load_filtered("assets/icons/icon_colossal_eye.png", ui_filter).await;
        let icon_divine_bell = load_filtered("assets/icons/icon_divine_bell.png", ui_filter).await;
        let icon_doomed_blade = load_filtered("assets/icons/icon_divine_rapier.png", ui_filter).await;
        let icon_fate_weaver = load_filtered("assets/icons/icon_fate_weaver.png", ui_filter).await;
        let icon_halo_radiance = load_filtered("assets/icons/icon_halo_radiance.png", ui_filter).await;
        let icon_revival_phylactery = load_filtered("assets/icons/icon_immortal_aegis.png", ui_filter).await;
        let icon_occult_prism = load_filtered("assets/icons/icon_octarine_core.png", ui_filter).await;
        let icon_resonant_strings = load_filtered("assets/icons/icon_resonant_strings.png", ui_filter).await;
        let icon_solar_relic = load_filtered("assets/icons/icon_solar_relic.png", ui_filter).await;
        let icon_soul_phantoms = load_filtered("assets/icons/icon_soul_phantoms.png", ui_filter).await;
        let icon_spectral_jar = load_filtered("assets/icons/icon_spectral_jar.png", ui_filter).await;
        let icon_stormhammer_core = load_filtered("assets/icons/icon_stormhammer_core.png", ui_filter).await;
        let icon_void_rift = load_filtered("assets/icons/icon_void_rift.png", ui_filter).await;
        let icon_faith_boomerang = load_filtered("assets/icons/icon_faith_boomerang.png", ui_filter).await;
        let icon_cursed_chalice = load_filtered("assets/icons/icon_cursed_chalice.png", ui_filter).await;
        let icon_astral_cloak = load_filtered("assets/icons/icon_astral_cloak.png", ui_filter).await;

        // Новые цельные иконки оружия и пассивок
        let icon_wind_blade = load_filtered("assets/icons/icon_wind_blade.png", ui_filter).await;
        let icon_arcane_scepter = load_filtered("assets/icons/icon_magic_wand.png", ui_filter).await;
        let icon_poison_orbs = load_filtered("assets/icons/icon_poison_orbs.png", ui_filter).await;
        let icon_executioner_axe = load_filtered("assets/icons/icon_executioner_axe.png", ui_filter).await;
        let icon_celestial_bow = load_filtered("assets/icons/icon_celestial_bow.png", ui_filter).await;
        let icon_speed_gloves = load_filtered("assets/icons/icon_speed_gloves.png", ui_filter).await;
        let icon_cooldown_tome = load_filtered("assets/icons/icon_cooldown_tome.png", ui_filter).await;
        let icon_light_armor = load_filtered("assets/icons/icon_light_armor.png", ui_filter).await;
        let icon_frost_ring = load_filtered("assets/icons/icon_frost_ring.png", ui_filter).await;
        let icon_chrono_hourglass = load_filtered("assets/icons/icon_chrono_hourglass.png", ui_filter).await;
        let icon_spore_mushroom = load_filtered("assets/icons/icon_spore_mushroom.png", ui_filter).await;

        // Иконки эволюций (1..10)
        let icon_evo_blade_squall = load_filtered("assets/icons/icon_evo_blade_storm.png", ui_filter).await;
        let icon_evo_nether_blaze = load_filtered("assets/icons/icon_evo_hellfire.png", ui_filter).await;
        let icon_evo_death_ray = load_filtered("assets/icons/icon_evo_death_ray.png", ui_filter).await;
        let icon_evo_light_bastion = load_filtered("assets/icons/icon_evo_divine_shield.png", ui_filter).await;
        let icon_evo_blizzard_storm = load_filtered("assets/icons/icon_evo_blizzard_storm.png", ui_filter).await;
        let icon_evo_toxic_pestilence = load_filtered("assets/icons/icon_evo_toxic_pestilence.png", ui_filter).await;
        let icon_evo_whirlwind_cleaver = load_filtered("assets/icons/icon_evo_whirlwind_cleaver.png", ui_filter).await;
        let icon_evo_starfall_barrage = load_filtered("assets/icons/icon_evo_starfall_barrage.png", ui_filter).await;
        let icon_evo_thunderstorm_wrath = load_filtered("assets/icons/icon_evo_thunderstorm_wrath.png", ui_filter).await;
        let icon_evo_blood_harvest = load_filtered("assets/icons/icon_evo_blood_harvest.png", ui_filter).await;

        let mut spot = Image::gen_image_color(96, 96, BLANK);
        for (i, rgba) in spot.bytes.chunks_exact_mut(4).enumerate() {
            let uv = (vec2((i % 96) as f32, (i / 96) as f32) - 47.5) / 47.5;
            let falloff = (1. - uv.length_squared()).max(0.);
            rgba.copy_from_slice(&[255, 255, 255, (255. * falloff * falloff) as u8]);
        }
        let pool = Texture2D::from_image(&spot);
        pool.set_filter(FilterMode::Linear);
        let mut textures = Self {
            pool,
            packs: packs::Catalog::open(),
            mob_atlas,
            skeleton,
            hound_frames,
            cultist,
            golem,
            kamikaze,
            shadow_demon,
            fire_elemental,
            bringer_death,
            mob_tier09,
            mob_tier10,
            mob_tier11,
            mob_tier12,
            mob_tier13,
            mob_tier14,
            mob_tier15,
            mob_tier16,
            hero_void_lord,
            hero_inferno_archdemon,
            knight_idle,
            knight_walk,
            knight_light,
            altar,
            lodges,
            walnut,
            wall,
            obelisk_dormant,
            obelisk_active,
            soul_crystal,
            soul_ethereal,
            soul_ethereal_sm,
            chest,
            floor_stone,
            wall_brick,
            floor_dungeon_plain,
            floor_dungeon_cracked,
            floor_dungeon_blood,
            floor_dungeon_runic,
            proj_wind,
            proj_fire,
            proj_magic,
            proj_holy,
            proj_ice,
            proj_poison,
            proj_axe,
            proj_arrow,
            proj_lightning,
            proj_dagger,
            proj_scythe,
            icon_sword,
            icon_shield,
            icon_wand,
            icon_ax,
            icon_bow,
            icon_glove,
            icon_armor,
            icon_elixir,
            icon_book,
            icon_ring,
            icon_bottle,
            icon_chest,
            icon_hourglass,
            icon_jewel,
            icon_fire_aura,
            icon_holy_hammer,
            icon_ice_shards,
            icon_thunder,
            icon_blood_daggers,
            icon_giant_heart,
            icon_crimson_heartstone,
            icon_eagle_scope,
            icon_magnet_sphere,
            icon_corrosive_flask,
            icon_singularity,
            icon_chain_frost,
            icon_brimstone,
            icon_missiles,
            icon_tesla_coil,
            icon_fortune_coin,
            icon_prismatic,
            icon_aegis,
            icon_aegis_orbiters,
            icon_elder_mage_shard,
            icon_blessed_core,
            icon_calamity_mortar,
            icon_chain_lightning,
            icon_falling_luminary,
            icon_cinder_heart,
            icon_colossal_eye,
            icon_divine_bell,
            icon_doomed_blade,
            icon_fate_weaver,
            icon_halo_radiance,
            icon_revival_phylactery,
            icon_occult_prism,
            icon_resonant_strings,
            icon_solar_relic,
            icon_soul_phantoms,
            icon_spectral_jar,
            icon_stormhammer_core,
            icon_void_rift,
            icon_faith_boomerang,
            icon_cursed_chalice,
            icon_astral_cloak,
            icon_wind_blade,
            icon_arcane_scepter,
            icon_poison_orbs,
            icon_executioner_axe,
            icon_celestial_bow,
            icon_speed_gloves,
            icon_cooldown_tome,
            icon_light_armor,
            icon_frost_ring,
            icon_chrono_hourglass,
            icon_spore_mushroom,
            icon_evo_blade_squall,
            icon_evo_nether_blaze,
            icon_evo_death_ray,
            icon_evo_light_bastion,
            icon_evo_blizzard_storm,
            icon_evo_toxic_pestilence,
            icon_evo_whirlwind_cleaver,
            icon_evo_starfall_barrage,
            icon_evo_thunderstorm_wrath,
            icon_evo_blood_harvest,
        };
        textures.activate_mob_pack(preference);
        textures
    }

    pub fn get_weapon_icon(&self, weapon_type: WeaponType) -> Option<&Texture2D> {
        match weapon_type {
            WeaponType::WindBlade => self.icon_wind_blade.as_ref().or(self.icon_sword.as_ref()),
            WeaponType::BladeSquall => self.icon_evo_blade_squall.as_ref().or(self.icon_wind_blade.as_ref()),
            WeaponType::FireAura => self.icon_fire_aura.as_ref().or(self.icon_elixir.as_ref()),
            WeaponType::NetherBlaze => self.icon_evo_nether_blaze.as_ref().or(self.icon_fire_aura.as_ref()),
            WeaponType::ArcaneScepter => self.icon_arcane_scepter.as_ref().or(self.icon_wand.as_ref()),
            WeaponType::DeathRay => self.icon_evo_death_ray.as_ref().or(self.icon_arcane_scepter.as_ref()),
            WeaponType::HolyHammer => self.icon_holy_hammer.as_ref().or(self.icon_shield.as_ref()),
            WeaponType::LightBastion => self.icon_evo_light_bastion.as_ref().or(self.icon_holy_hammer.as_ref()),
            WeaponType::IceShards => self.icon_ice_shards.as_ref().or(self.icon_ring.as_ref()),
            WeaponType::BlizzardStorm => self.icon_evo_blizzard_storm.as_ref().or(self.icon_ice_shards.as_ref()),
            WeaponType::PoisonOrbs => self.icon_poison_orbs.as_ref().or(self.icon_corrosive_flask.as_ref()),
            WeaponType::ToxicPestilence => self.icon_evo_toxic_pestilence.as_ref().or(self.icon_poison_orbs.as_ref()),
            WeaponType::ExecutionerAxe => self.icon_executioner_axe.as_ref().or(self.icon_ax.as_ref()),
            WeaponType::WhirlwindCleaver => self.icon_evo_whirlwind_cleaver.as_ref().or(self.icon_executioner_axe.as_ref()),
            WeaponType::CelestialBow => self.icon_celestial_bow.as_ref().or(self.icon_bow.as_ref()),
            WeaponType::StarfallBarrage => self.icon_evo_starfall_barrage.as_ref().or(self.icon_celestial_bow.as_ref()),
            WeaponType::ThunderOrb => self.icon_thunder.as_ref().or(self.icon_jewel.as_ref()),
            WeaponType::ThunderstormWrath => self.icon_evo_thunderstorm_wrath.as_ref().or(self.icon_thunder.as_ref()),
            WeaponType::BloodDaggers => self.icon_blood_daggers.as_ref().or(self.icon_sword.as_ref()),
            WeaponType::BloodHarvest => self.icon_evo_blood_harvest.as_ref().or(self.icon_blood_daggers.as_ref()),
            WeaponType::SingularityOrb => self.icon_singularity.as_ref().or(self.icon_jewel.as_ref()),
            WeaponType::EventHorizon => self.icon_void_rift.as_ref().or(self.icon_singularity.as_ref()),
            WeaponType::ChainFrost => self.icon_chain_frost.as_ref().or(self.icon_ring.as_ref()),
            WeaponType::AbsoluteZero => self.icon_occult_prism.as_ref().or(self.icon_chain_frost.as_ref()),
            WeaponType::BrimstoneRay => self.icon_brimstone.as_ref().or(self.icon_fire_aura.as_ref()),
            WeaponType::InfernalCataclysm => self.icon_falling_luminary.as_ref().or(self.icon_brimstone.as_ref()),
            WeaponType::MissileSwarm => self.icon_missiles.as_ref().or(self.icon_bow.as_ref()),
            WeaponType::DoomsdayBarrage => self.icon_calamity_mortar.as_ref().or(self.icon_missiles.as_ref()),
            WeaponType::ChainLightning => self.icon_chain_lightning.as_ref().or(self.icon_thunder.as_ref()),
            WeaponType::StormGodWrath => self.icon_stormhammer_core.as_ref().or(self.icon_chain_lightning.as_ref()),
            WeaponType::DivineBell => self.icon_divine_bell.as_ref().or(self.icon_holy_hammer.as_ref()),
            WeaponType::CathedralAura => self.icon_halo_radiance.as_ref().or(self.icon_divine_bell.as_ref()),
            WeaponType::SoulPhantoms => self.icon_soul_phantoms.as_ref().or(self.icon_wand.as_ref()),
            WeaponType::BansheeWail => self.icon_spectral_jar.as_ref().or(self.icon_soul_phantoms.as_ref()),
            WeaponType::AegisOrbiters => self.icon_aegis_orbiters.as_ref().or(self.icon_shield.as_ref()),
            WeaponType::InvincibleBastion => self.icon_revival_phylactery.as_ref().or(self.icon_aegis_orbiters.as_ref()),
            WeaponType::FallingLuminary => self.icon_falling_luminary.as_ref().or(self.icon_fire_aura.as_ref()),
            WeaponType::ArmageddonStorm => self.icon_cinder_heart.as_ref().or(self.icon_falling_luminary.as_ref()),
            WeaponType::VoidRift => self.icon_void_rift.as_ref().or(self.icon_singularity.as_ref()),
            WeaponType::SingularityCollapse => self.icon_occult_prism.as_ref().or(self.icon_void_rift.as_ref()),
            WeaponType::SacredScriptures => self.icon_cooldown_tome.as_ref().or(self.icon_book.as_ref()),
            WeaponType::InfernalLiturgy => self.icon_cinder_heart.as_ref().or(self.icon_cooldown_tome.as_ref()),
            WeaponType::FaithBoomerang => self.icon_faith_boomerang.as_ref().or(self.icon_wind_blade.as_ref()).or(self.icon_sword.as_ref()),
            WeaponType::HeavenlyJudgment => self.icon_evo_blade_squall.as_ref().or(self.icon_fortune_coin.as_ref()),
            WeaponType::CursedChalice => self.icon_cursed_chalice.as_ref().or(self.icon_corrosive_flask.as_ref()).or(self.icon_bottle.as_ref()),
            WeaponType::BloodDeluge => self.icon_crimson_heartstone.as_ref().or(self.icon_corrosive_flask.as_ref()),
            WeaponType::VampiricAura => self.icon_fire_aura.as_ref().or(self.icon_ring.as_ref()),
            WeaponType::SoulFeast => self.icon_spectral_jar.as_ref().or(self.icon_fire_aura.as_ref()),
            WeaponType::RunicPrism => self.icon_prismatic.as_ref().or(self.icon_jewel.as_ref()),
            WeaponType::SpatialShatter => self.icon_occult_prism.as_ref().or(self.icon_prismatic.as_ref()),
            WeaponType::AbyssalBeam => self.icon_void_rift.as_ref().or(self.icon_arcane_scepter.as_ref()),
            WeaponType::ApocalypseCascade => self.icon_falling_luminary.as_ref().or(self.icon_void_rift.as_ref()),
            WeaponType::ChronoStasis => self.icon_chrono_hourglass.as_ref().or(self.icon_hourglass.as_ref()),
            WeaponType::InfiniteDilation => self.icon_singularity.as_ref().or(self.icon_chrono_hourglass.as_ref()),
            WeaponType::AstralCloak => self.icon_astral_cloak.as_ref().or(self.icon_aegis.as_ref()).or(self.icon_shield.as_ref()),
            WeaponType::BloodEmperorShroud => self.icon_revival_phylactery.as_ref().or(self.icon_aegis.as_ref()),
        }
    }

    pub fn get_passive_icon(&self, passive_type: PassiveType) -> Option<&Texture2D> {
        match passive_type {
            PassiveType::SpeedGloves => self.icon_speed_gloves.as_ref().or(self.icon_glove.as_ref()),
            PassiveType::GiantHeart => self.icon_giant_heart.as_ref().or(self.icon_chest.as_ref()),
            PassiveType::CooldownTome => self.icon_cooldown_tome.as_ref().or(self.icon_book.as_ref()),
            PassiveType::LightArmor => self.icon_light_armor.as_ref().or(self.icon_armor.as_ref()),
            PassiveType::FrostRing => self.icon_frost_ring.as_ref().or(self.icon_ring.as_ref()),
            PassiveType::CorrosiveFlask => self.icon_corrosive_flask.as_ref().or(self.icon_bottle.as_ref()),
            PassiveType::CrimsonHeartstone => self.icon_crimson_heartstone.as_ref().or(self.icon_jewel.as_ref()),
            PassiveType::EagleScope => self.icon_eagle_scope.as_ref().or(self.icon_ring.as_ref()),
            PassiveType::ChronoHourglass => self.icon_chrono_hourglass.as_ref().or(self.icon_hourglass.as_ref()),
            PassiveType::SporeMushroom => self.icon_spore_mushroom.as_ref(),
            PassiveType::MagnetSphere => self.icon_magnet_sphere.as_ref().or(self.icon_jewel.as_ref()),
            PassiveType::TeslaCoil => self.icon_tesla_coil.as_ref().or(self.icon_jewel.as_ref()),
            PassiveType::FortuneCoin => self.icon_fortune_coin.as_ref().or(self.icon_jewel.as_ref()),
            PassiveType::PrismaticFocus => self.icon_prismatic.as_ref().or(self.icon_ring.as_ref()),
            PassiveType::TitanAegis => self.icon_aegis.as_ref().or(self.icon_armor.as_ref()),
            PassiveType::RevivalPhylactery => self.icon_revival_phylactery.as_ref().or(self.icon_shield.as_ref()),
            PassiveType::ElderMageShard => self.icon_elder_mage_shard.as_ref().or(self.icon_wand.as_ref()),
            PassiveType::DoomedBlade => self.icon_doomed_blade.as_ref().or(self.icon_sword.as_ref()),
            PassiveType::OccultPrism => self.icon_occult_prism.as_ref().or(self.icon_jewel.as_ref()),
            PassiveType::SolarRelic => self.icon_solar_relic.as_ref().or(self.icon_ring.as_ref()),
            PassiveType::StaticCore => self.icon_stormhammer_core.as_ref().or(self.icon_thunder.as_ref()),
            PassiveType::ColossalEye => self.icon_colossal_eye.as_ref().or(self.icon_jewel.as_ref()),
            PassiveType::BlessedHeart => self.icon_blessed_core.as_ref().or(self.icon_giant_heart.as_ref()),
            PassiveType::Pyromaniac => self.icon_cinder_heart.as_ref().or(self.icon_fire_aura.as_ref()),
            PassiveType::SoulHarvester => self.icon_spectral_jar.as_ref().or(self.icon_bottle.as_ref()),
            PassiveType::DivinityAura => self.icon_halo_radiance.as_ref().or(self.icon_holy_hammer.as_ref()),
            PassiveType::UkuleleResonance => self.icon_resonant_strings.as_ref().or(self.icon_bow.as_ref()),
            PassiveType::FateWeaver => self.icon_fate_weaver.as_ref().or(self.icon_fortune_coin.as_ref()),
            PassiveType::CalamityMortar => self.icon_calamity_mortar.as_ref().or(self.icon_missiles.as_ref()),
            PassiveType::TwinPrism => self.icon_prismatic.as_ref().or(self.icon_jewel.as_ref()),
            PassiveType::AbyssalBrazier => self.icon_cinder_heart.as_ref().or(self.icon_fire_aura.as_ref()),
            PassiveType::AbyssalCurseStone => self.icon_crimson_heartstone.as_ref().or(self.icon_jewel.as_ref()),
            PassiveType::MoonDew => self.icon_frost_ring.as_ref().or(self.icon_ring.as_ref()),
            PassiveType::GoldenSeal => self.icon_solar_relic.as_ref().or(self.icon_jewel.as_ref()),
            PassiveType::TitanBloodArmor => self.icon_aegis.as_ref().or(self.icon_armor.as_ref()),
            PassiveType::FrenzyIchor => self.icon_crimson_heartstone.as_ref().or(self.icon_sword.as_ref()),
            PassiveType::MartyrVanguard => self.icon_speed_gloves.as_ref().or(self.icon_aegis.as_ref()),
        }
    }

    pub fn get_mob_texture(&self, tier: u8, frame: usize) -> Option<&Texture2D> {
        match tier {
            1 => self.skeleton.as_ref(),
            2 => {
                if !self.hound_frames.is_empty() {
                    Some(&self.hound_frames[frame % self.hound_frames.len()])
                } else {
                    None
                }
            }
            3 => self.cultist.as_ref(),
            4 => self.golem.as_ref(),
            5 => self.kamikaze.as_ref(),
            6 => self.shadow_demon.as_ref(),
            7 => self.fire_elemental.as_ref(),
            8 => self.bringer_death.as_ref(),
            9 => self.mob_tier09.as_ref(),
            10 => self.mob_tier10.as_ref(),
            11 => self.mob_tier11.as_ref(),
            12 => self.mob_tier12.as_ref(),
            13 => self.mob_tier13.as_ref(),
            14 => self.mob_tier14.as_ref(),
            15 => self.mob_tier15.as_ref(),
            16 => self.mob_tier16.as_ref(),
            17 => self.hero_void_lord.as_ref().or(self.shadow_demon.as_ref()).or(self.bringer_death.as_ref()),
            18 => self.hero_inferno_archdemon.as_ref().or(self.fire_elemental.as_ref()).or(self.bringer_death.as_ref()),
            _ => None,
        }
    }

    pub(crate) fn silhouette(&self) -> Option<&Texture2D> {
        self.mob_atlas.as_ref().map(|atlas| &atlas.silhouette)
    }

    pub(crate) fn arena_mob_sprite(&self, tier: u8, frame: usize) -> Option<(&Texture2D, Option<Rect>)> {
        if let Some(atlas) = &self.mob_atlas {
            let tiers: &[u8] = match tier {
                17 => &[17, 6, 8],
                18 => &[18, 7, 8],
                _ => std::slice::from_ref(&tier),
            };
            for candidate in tiers {
                if let Some(frames) = candidate.checked_sub(1).and_then(|index| atlas.frames.get(usize::from(index))) {
                    if !frames.is_empty() {
                        return Some((&atlas.texture, Some(frames[frame % frames.len()])));
                    }
                }
            }
        }
        self.get_mob_texture(tier, frame).map(|texture| (texture, None))
    }

    pub(crate) fn arena_mob_shadow(&self) -> Option<(&Texture2D, Rect)> {
        self.mob_atlas.as_ref().map(|atlas| (&atlas.texture, atlas.shadow))
    }

    pub fn get_projectile_texture(&self, damage_type: DamageType) -> Option<&Texture2D> {
        match damage_type {
            DamageType::Physical => self.proj_wind.as_ref(),
            DamageType::Fire => self.proj_fire.as_ref(),
            DamageType::Ice => self.proj_ice.as_ref(),
            DamageType::Holy => self.proj_holy.as_ref(),
            DamageType::Poison => self.proj_poison.as_ref(),
            DamageType::True => self.proj_magic.as_ref(),
        }
    }

    pub fn get_weapon_projectile_texture(&self, weapon: Option<WeaponType>, damage_type: DamageType) -> Option<&Texture2D> {
        if let Some(w) = weapon {
            match w {
                WeaponType::ExecutionerAxe | WeaponType::WhirlwindCleaver => return self.proj_axe.as_ref(),
                WeaponType::CelestialBow | WeaponType::StarfallBarrage => return self.proj_arrow.as_ref(),
                WeaponType::ThunderOrb | WeaponType::ThunderstormWrath => return self.proj_lightning.as_ref(),
                WeaponType::ChainLightning | WeaponType::StormGodWrath => return self.proj_lightning.as_ref(),
                WeaponType::BloodDaggers | WeaponType::BloodHarvest => return self.proj_dagger.as_ref(),
                WeaponType::FaithBoomerang | WeaponType::HeavenlyJudgment => return self.proj_wind.as_ref(),
                WeaponType::SoulPhantoms | WeaponType::BansheeWail => return self.soul_ethereal.as_ref().or(self.proj_magic.as_ref()),
                WeaponType::FallingLuminary | WeaponType::ArmageddonStorm => return self.proj_fire.as_ref(),
                WeaponType::RunicPrism | WeaponType::SpatialShatter => return self.proj_holy.as_ref(),
                _ => {}
            }
        }
        self.get_projectile_texture(damage_type)
    }
}
