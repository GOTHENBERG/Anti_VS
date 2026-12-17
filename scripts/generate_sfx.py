#!/usr/bin/env python3
"""Cozy Noir / Velvet - original procedural foley. Python 3 + FFmpeg/libvorbis.

No sampled recordings, instruments, playlist reads, network, or runtime synthesis.
The generator writes a fresh staging directory; never a working checkout.
Rebuilding byte-identical Ogg files requires the same FFmpeg/libvorbis build.
"""
import argparse
from atelier import perform as atelier_perform, score as atelier_score
from array import array
from hashlib import sha256
from math import exp, sin, tanh, tau
from pathlib import Path
import random
import subprocess
import sys
import wave

from asset_output import parse_generation_args

RATE = 44100
# Event lengths in ms. Alternate dash and hit use pre-existing asset paths.
CUES = {
    "boss_hit.ogg": 176, "boss_hit_metal.ogg": 170,
    "boss_dash.wav": 238, "boss_dash.ogg": 236,
    "boss_level_up.ogg": 565, "boss_death.ogg": 840,
    "blade_slash.ogg": 183, "fire_blast.ogg": 248, "laser_beam.ogg": 228,
    "magic_wand.ogg": 204, "lightning_strike.ogg": 219,
    "ice_freeze.ogg": 240, "rocket_swarm.ogg": 287,
    "summon_mob.ogg": 258, "altar_build.ogg": 366, "upgrade_grade.ogg": 306,
    "ui_click.wav": 73, "book_open.ogg": 219, "book_close.ogg": 204,
    "obelisk_activate.wav": 740,
    "atelier_wind_blade.wav": 206,
    "atelier_wind_blade_b.wav": 206,
    "atelier_blade_squall.wav": 283,
    "atelier_blade_squall_b.wav": 283,
    "atelier_fire_aura.wav": 186,
    "atelier_fire_aura_b.wav": 186,
    "atelier_nether_blaze.wav": 268,
    "atelier_nether_blaze_b.wav": 268,
    "atelier_arcane_scepter.wav": 158,
    "atelier_arcane_scepter_b.wav": 158,
    "atelier_death_ray.wav": 296,
    "atelier_death_ray_b.wav": 296,
    "atelier_holy_hammer.wav": 202,
    "atelier_holy_hammer_b.wav": 202,
    "atelier_light_bastion.wav": 310,
    "atelier_light_bastion_b.wav": 310,
    "atelier_ice_shards.wav": 183,
    "atelier_ice_shards_b.wav": 183,
    "atelier_blizzard_storm.wav": 337,
    "atelier_blizzard_storm_b.wav": 337,
    "atelier_poison_orbs.wav": 241,
    "atelier_poison_orbs_b.wav": 241,
    "atelier_toxic_pestilence.wav": 313,
    "atelier_executioner_axe.wav": 225,
    "atelier_executioner_axe_b.wav": 225,
    "atelier_whirlwind_cleaver.wav": 278,
    "atelier_whirlwind_cleaver_b.wav": 278,
    "atelier_celestial_bow.wav": 187,
    "atelier_celestial_bow_b.wav": 187,
    "atelier_starfall_barrage.wav": 277,
    "atelier_starfall_barrage_b.wav": 277,
    "atelier_thunder_orb.wav": 221,
    "atelier_thunder_orb_b.wav": 221,
    "atelier_thunderstorm_wrath.wav": 347,
    "atelier_blood_daggers.wav": 160,
    "atelier_blood_daggers_b.wav": 160,
    "atelier_blood_harvest.wav": 249,
    "atelier_blood_harvest_b.wav": 249,
    "atelier_singularity_orb.wav": 276,
    "atelier_singularity_orb_b.wav": 276,
    "atelier_event_horizon.wav": 376,
    "atelier_chain_frost.wav": 225,
    "atelier_chain_frost_b.wav": 225,
    "atelier_absolute_zero.wav": 295,
    "atelier_absolute_zero_b.wav": 295,
    "atelier_brimstone_ray.wav": 218,
    "atelier_brimstone_ray_b.wav": 218,
    "atelier_infernal_cataclysm.wav": 297,
    "atelier_missile_swarm.wav": 249,
    "atelier_missile_swarm_b.wav": 249,
    "atelier_doomsday_barrage.wav": 318,
    "atelier_chain_lightning.wav": 161,
    "atelier_chain_lightning_b.wav": 161,
    "atelier_storm_god_wrath.wav": 245,
    "atelier_storm_god_wrath_b.wav": 245,
    "atelier_divine_bell.wav": 365,
    "atelier_divine_bell_b.wav": 365,
    "atelier_cathedral_aura.wav": 475,
    "atelier_soul_phantoms.wav": 255,
    "atelier_soul_phantoms_b.wav": 255,
    "atelier_banshee_wail.wav": 304,
    "atelier_aegis_orbiters.wav": 178,
    "atelier_aegis_orbiters_b.wav": 178,
    "atelier_invincible_bastion.wav": 307,
    "atelier_invincible_bastion_b.wav": 307,
    "atelier_falling_luminary.wav": 257,
    "atelier_falling_luminary_b.wav": 257,
    "atelier_armageddon_storm.wav": 355,
    "atelier_void_rift.wav": 220,
    "atelier_void_rift_b.wav": 220,
    "atelier_singularity_collapse.wav": 309,
    "atelier_sacred_scriptures.wav": 222,
    "atelier_sacred_scriptures_b.wav": 222,
    "atelier_infernal_liturgy.wav": 265,
    "atelier_infernal_liturgy_b.wav": 265,
    "atelier_faith_boomerang.wav": 214,
    "atelier_faith_boomerang_b.wav": 214,
    "atelier_heavenly_judgment.wav": 298,
    "atelier_cursed_chalice.wav": 271,
    "atelier_cursed_chalice_b.wav": 271,
    "atelier_blood_deluge.wav": 359,
    "atelier_vampiric_aura.wav": 218,
    "atelier_vampiric_aura_b.wav": 218,
    "atelier_soul_feast.wav": 342,
    "atelier_soul_feast_b.wav": 342,
    "atelier_runic_prism.wav": 155,
    "atelier_runic_prism_b.wav": 155,
    "atelier_spatial_shatter.wav": 267,
    "atelier_abyssal_beam.wav": 261,
    "atelier_abyssal_beam_b.wav": 261,
    "atelier_apocalypse_cascade.wav": 356,
    "atelier_chrono_stasis.wav": 224,
    "atelier_chrono_stasis_b.wav": 224,
    "atelier_infinite_dilation.wav": 341,
    "atelier_astral_cloak.wav": 221,
    "atelier_blood_emperor_shroud.wav": 339,
    "atelier_meditation.wav": 390,
    "atelier_meditation_end.wav": 150,
    "atelier_meditation_end_b.wav": 150,
    "atelier_link_contact.wav": 182,
    "atelier_link_contact_b.wav": 182,
    "atelier_revive_start.wav": 330,
    "atelier_revive_break.wav": 205,
    "atelier_revive_done.wav": 488,
    "atelier_barrier.wav": 211,
    "atelier_parry.wav": 187,
    "atelier_parry_b.wav": 187,
    "atelier_chain_jump.wav": 178,
    "atelier_chain_jump_b.wav": 178,
    "atelier_mortar.wav": 243,
    "atelier_mortar_b.wav": 243,
    "atelier_ember.wav": 179,
    "atelier_ember_b.wav": 179,
    "atelier_harvest_soul.wav": 258,
    "atelier_harvest_soul_b.wav": 258,
    "atelier_phylactery.wav": 425,
    "atelier_spores.wav": 221,
    "atelier_spores_b.wav": 221,
    "atelier_evolve.wav": 429,
    "atelier_wall.wav": 269,
    "atelier_fury.wav": 271,
    "atelier_carapace.wav": 303,
    "atelier_plague.wav": 251,
    "atelier_altar_wave.wav": 127,
    "atelier_altar_wave_b.wav": 127,
    "atelier_altar_mend.wav": 209,
    "atelier_altar_mend_b.wav": 209,
    "atelier_altar_break.wav": 319,
    "atelier_rift_breach.wav": 471,
    "atelier_rift_close.wav": 467,
    "atelier_volley03.wav": 130,
    "atelier_volley03_b.wav": 130,
    "atelier_volley07.wav": 175,
    "atelier_volley07_b.wav": 175,
    "atelier_volley08.wav": 220,
    "atelier_volley08_b.wav": 220,
    "atelier_volley11.wav": 190,
    "atelier_volley11_b.wav": 190,
    "atelier_volley15.wav": 208,
    "atelier_volley15_b.wav": 208,
    "atelier_volley16.wav": 263,
    "atelier_volley16_b.wav": 263,
    "atelier_kamikaze05.wav": 302,
    "atelier_hole_warn.wav": 435,
    "atelier_hole_live.wav": 367,
    "atelier_twins.wav": 256,
    "atelier_absorb.wav": 295,
    "atelier_nova.wav": 317,
    "atelier_echo.wav": 142,
    "atelier_echo_b.wav": 142,
    "atelier_magma.wav": 279,
    "atelier_cage.wav": 325,
    "atelier_burning_shell.wav": 272,
    "atelier_meteor.wav": 438,
    "atelier_hero_rage.wav": 292,
    "atelier_call01.wav": 296,
    "atelier_call02.wav": 296,
    "atelier_call03.wav": 296,
    "atelier_call04.wav": 296,
    "atelier_call05.wav": 296,
    "atelier_call06.wav": 296,
    "atelier_call07.wav": 296,
    "atelier_call08.wav": 296,
    "atelier_call09.wav": 296,
    "atelier_call10.wav": 296,
    "atelier_call11.wav": 296,
    "atelier_call12.wav": 296,
    "atelier_call13.wav": 296,
    "atelier_call14.wav": 296,
    "atelier_call15.wav": 296,
    "atelier_call16.wav": 296,
    "atelier_call17.wav": 422,
    "atelier_call18.wav": 422,
    "atelier_build01.wav": 373,
    "atelier_build02.wav": 373,
    "atelier_build03.wav": 373,
    "atelier_build04.wav": 373,
    "atelier_build05.wav": 373,
    "atelier_build06.wav": 373,
    "atelier_build07.wav": 373,
    "atelier_build08.wav": 373,
    "atelier_build09.wav": 373,
    "atelier_build10.wav": 373,
    "atelier_build11.wav": 373,
    "atelier_build12.wav": 373,
    "atelier_build13.wav": 373,
    "atelier_build14.wav": 373,
    "atelier_build15.wav": 373,
    "atelier_build16.wav": 373,
}

# Inharmonic ratios, relative strength and decay. Wood absorbs; a brass plate rings.
OAK = [(1., 1., 1.), (1.74, .52, .65), (2.59, .25, .42), (4.31, .16, .23)]
BRASS = [(1., .71, 1.), (1.011, .49, .84), (1.89, .37, .51),
         (2.83, .29, .42), (4.16, .11, .27)]
GLASS = [(1., 1., 1.), (1.007, .38, .74), (2.70, .19, .52), (3.81, .073, .31)]


class Foley:
    """An onset, a material body, a tail; all times in milliseconds."""
    def __init__(self, name):
        self.name = name
        self.rng = random.Random("noir-foley-1/" + name)
        self.samples = [0.] * round(RATE * CUES[name] / 1000)

    def add(self, at, amp, low, high, attack, decay, *, noise=False):
        # A moving centre frequency for both rubbed noise and solid resonances.
        first = round(at * RATE / 1000)
        n = min(len(self.samples) - first, int((attack + 8 * decay) * RATE / 1000))
        if n <= 0:
            return
        phase = slow = fast = 0.
        fall = exp(-1000 / (RATE * decay))
        warm = exp(-1000 / (RATE * attack))
        sweep = exp(-1000 / (RATE * (attack + decay * .61)))
        d = a = k = 1.
        for i in range(n):
            hz = high + (low - high) * k
            if noise:
                white = self.rng.uniform(-1, 1)
                # Differenced lowpasses: coloured cloth, air or paper, not white hiss.
                fast += (white - fast) * min(.89, hz * tau / RATE)
                slow += (fast - slow) * (hz * 1.54 / RATE)
                x = (fast - slow) * 2.7
            else:
                phase += tau * hz / RATE
                x = sin(phase)
            self.samples[first + i] += amp * (1 - a) * d * x
            d *= fall
            a *= warm
            k *= sweep

    def brush(self, at, amp, start, end, rise, fall):
        # A fabric edge glides into contact, even on a very short grain.
        self.add(at, amp, start, end, max(2.1, rise), fall, noise=True)

    def tap(self, at, amp, hz, material=OAK, decay=23, attack=.7):
        # A felt mallet, not a pin: later onset and faster loss of upper partials.
        rise = max(attack, 2.5 if material is OAK else 3.6)
        for ratio, level, damping in material:
            f = hz * ratio * self.rng.uniform(.997, 1.003)
            edge = 1. / (1. + (f / 3150.) ** 2)
            self.add(at, amp * level * edge, f * 1.008, f, rise, decay * damping)
        self.brush(at, amp * .176, 2550, 980, 2.4, 6.1)

    def grit(self, at, span, gain, hz, count):
        for _ in range(count):
            p = self.rng.random()
            self.brush(at + p * span, gain * self.rng.uniform(.35, 1.) * (1 - .62 * p),
                       hz * self.rng.uniform(.63, 1.18), hz * .42, 2.2, self.rng.uniform(4, 9))

    def finish(self):
        # Remove DC and subsonics. Short diffuse returns suggest the same small room.
        low = 0.
        dry = []
        for x in self.samples:
            low += .0052 * (x - low)
            dry.append(x - low)
        room = dry[:]
        for ms, level in [(11.7, .089), (18.5, -.061), (32.1, .046), (49.8, .032)]:
            offset = round(RATE * ms / 1000)
            for i in range(offset, len(dry)):
                room[i] += level * dry[i-offset]
        peak = max(map(abs, room))
        # Fold the top gently after (not before) the soft knee. Keep a dry edge:
        # page noise and movement still need to separate from body impacts.
        airy = self.name in ("book_open.ogg", "boss_dash.wav", "boss_dash.ogg",
                             "blade_slash.ogg", "summon_mob.ogg")
        corner = 2360 if airy else 2110
        k1 = 1 - exp(-tau * corner / RATE)
        k2 = 1 - exp(-tau * 5200 / RATE)
        # Balance spectral weight and measured body energy. Leave
        # the soft key and repeated spells below the rare state-change cues.
        key = self.name == "ui_click.wav"
        accent = self.name in ("boss_level_up.ogg", "obelisk_activate.wav", "ice_freeze.ogg")
        knee = 1.52 if airy or accent else 1.34
        trim = .594 if key else (.75 if airy or accent else .69)
        first = second = 0.
        onset = RATE * (.0038 if self.name == "ui_click.wav" else .0055)
        data = array("h")
        for i, s in enumerate(room):
            x = tanh(knee * s / peak)
            first += k1 * (x - first)
            second += k2 * (first - second)
            y = .287 * x + .713 * second
            fade = sin(min(1., i / onset, (len(room) - i - 1) / 600) * tau / 4) ** 2
            data.append(round(32767 * trim * fade * y))
        if sys.byteorder != "little":
            data.byteswap()
        return data.tobytes()


_ATELIER = atelier_score()


def synth(name):
    if name in _ATELIER:
        return atelier_perform(_ATELIER[name])
    s = Foley(name)
    t, n, g, v = s.tap, s.brush, s.grit, s.add
    if name == "ui_click.wav":             # Felted lever, small brass return
        t(0, .6, 514, decay=12, attack=3.4)
        t(20, .20, 995, BRASS, 11, 4)
        n(1, .299, 1920, 530, 3, 10)
    elif name == "book_open.ogg":         # Leather hinge and a fan of page edges
        t(0, .21, 325, decay=13)
        n(4, .76, 790, 2180, 24, 71)
        n(54, .37, 1900, 450, 26, 49)
        g(33, 108, .16, 2250, 14)
        t(136, .16, 499, decay=9)
    elif name == "book_close.ogg":
        n(0, .41, 2400, 680, 12, 32)
        t(49, .63, 209, decay=23)
        v(52, .49, 156, 89, 3, 24)
        n(50, .48, 1380, 305, 3.5, 16)
        t(74, .11, 971, BRASS, 11)
    elif name in ("boss_hit.ogg", "boss_hit_metal.ogg"):
        alt = name.endswith("metal.ogg")
        v(0, .78, 180 if alt else 156, 76, 3.3, 25)
        t(2, .33, 377 if alt else 330, BRASS, 26)
        n(1, .66, 2010, 680, 3.5, 17)
        t(19 if alt else 23, .18, 948 if alt else 829, BRASS, 24, 4)
        g(4, 29, .17, 1840, 4)
    elif name in ("boss_dash.wav", "boss_dash.ogg"):
        alt = name.endswith(".ogg")
        n(0, .97, 550, 2400 if alt else 2050, 20, 38)
        n(23, .85, 1880, 195, 22, 48)
        n(56, .61, 1100, 345, 13, 44)
        v(12, .26, 216, 76 if alt else 88, 9, 41)
        t(98 if alt else 82, .11, 677 if alt else 595, BRASS, 22)
    elif name == "boss_level_up.ogg":    # Stage spot opening; no jingles
        n(0, .48, 520, 2930, 44, 81)
        t(32, .22, 375, decay=32)
        t(70, .37, 885, BRASS, 109, 11)
        t(77, .22, 1355, GLASS, 89, 13)
        n(114, .14, 2480, 610, 40, 82)
    elif name == "boss_death.ogg":       # Curtain weight, velvet drop, catch
        t(0, .52, 139, decay=77, attack=5)
        v(0, .62, 137, 57, 6, 147)
        n(19, .61, 1320, 184, 9, 164)
        t(82, .19, 499, BRASS, 99, 3)
        n(168, .6, 1320, 283, 108, 141)
        t(349, .32, 152, decay=59)
        t(415, .11, 225, decay=34)
    elif name == "blade_slash.ogg":
        n(0, .75, 905, 2990, 11, 24)
        n(14, .69, 2060, 265, 8, 32)
        v(8, .19, 893, 332, 8, 26)
        t(29, .18, 985, BRASS, 24)
        t(37, .15, 329, decay=19)
    elif name == "fire_blast.ogg":
        v(1, .65, 176, 69, 5, 43)
        n(0, 1.13, 1370, 171, 5, 47)
        n(13, .94, 715, 143, 15, 60)
        g(10, 103, .21, 2010, 13)
    elif name == "laser_beam.ogg":       # Drawn glass friction, short undertow
        n(0, .49, 1940, 453, 7, 40)
        v(0, .34, 938, 275, 9, 52)
        v(8, .15, 965, 306, 11, 42)
        v(2, .31, 423, 139, 4, 48)
        t(22, .08, 1180, GLASS, 24)
    elif name == "magic_wand.ogg":
        n(0, .38, 450, 1880, 9, 26)
        t(9, .2, 505, decay=16)
        t(23, .30, 741, GLASS, 39, 6)
        t(28, .14, 1185, BRASS, 31, 7)
        g(16, 33, .09, 3040, 4)
    elif name == "lightning_strike.ogg":
        n(0, .69, 2500, 970, 3.7, 14)
        g(5, 46, .32, 2260, 7)
        n(21, .9, 980, 147, 2, 41)
        v(15, .55, 254, 96, 4, 34)
        t(42, .21, 659, BRASS, 25)
    elif name == "ice_freeze.ogg":
        n(0, .43, 2130, 1030, 6, 24)
        g(0, 58, .15, 2220, 6)
        for at, freq, amp in [(0, 1228, .29), (19, 1741, .115), (47, 926, .22), (83, 1444, .10)]:
            t(at, amp, freq, GLASS, 32, 5)
    elif name == "rocket_swarm.ogg":
        for i, ms in enumerate([0, 43, 103]):
            t(ms, .24, 361 - 36 * i, decay=13)
            n(ms+6, .74, 1250 + 125 * i, 345, 6, 28)
            v(ms+2, .26, 263 + 49 * i, 115, 4, 34)
        n(5, .46, 725, 279, 42, 67)
    elif name == "summon_mob.ogg":
        n(0, .89, 310, 1770, 36, 66)
        v(12, .26, 140, 268, 28, 53)
        t(77, .33, 298, decay=26)
        t(102, .17, 765, BRASS, 29)
    elif name == "altar_build.ogg":
        t(1, .74, 226, decay=36)
        n(2, .53, 1460, 410, 4, 29)
        g(8, 75, .2, 1240, 9)
        t(69, .49, 269, decay=28)
        t(110, .24, 647, BRASS, 48)
        t(118, .14, 1210, BRASS, 30)
    elif name == "upgrade_grade.ogg":
        t(1, .43, 421, decay=18, attack=4)
        t(28, .22, 696, decay=11)
        t(56, .35, 924, BRASS, 59)
        t(60, .13, 1324, GLASS, 30, 5)
        g(4, 43, .14, 1610, 6)
    elif name == "obelisk_activate.wav":
        t(0, .43, 181, decay=41)
        v(1, .43, 126, 80, 3, 77)
        n(1, .47, 419, 2188, 29, 128)
        t(68, .32, 428, BRASS, 136, 18)
        t(82, .17, 958, GLASS, 122, 21)
        g(61, 118, .073, 2280, 8)
    else:
        raise ValueError(name)
    return s.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    dest = parse_generation_args(parser, Path(__file__).stem).out_root / "assets" / "audio"
    dest.mkdir(parents=True)
    for name in CUES:
        pcm = synth(name)
        path = dest / name
        if path.suffix == ".wav":
            with wave.open(str(path), "wb") as out:
                out.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
                out.writeframes(pcm)
        else:
            subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-f", "s16le",
                            "-ar", str(RATE), "-ac", "1", "-i", "-", "-map_metadata", "-1",
                            "-c:a", "libvorbis", "-q:a", "6", "-flags:a", "+bitexact",
                            "-fflags", "+bitexact", "-n", str(path)], input=pcm, check=True)
        print(sha256(path.read_bytes()).hexdigest(), path)


if __name__ == "__main__":
    main()
