"""Import approved sprite releases. Archive = fixed header, JSON index, deduplicated PNG bytes.

Run only when importing/replacing art; a regular build uses the checked-in archive.
The PNG frame order is shared with src/render/textures/packs.rs.
"""
import argparse
import json
from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1]
FRAMES = (
    "mob_skeleton_white", *(f"mob_hound_{i}" for i in range(4)), "mob_cultist", "mob_golem",
    "mob_kamikaze", "mob_shadow_demon", "mob_fire_elemental", "mob_bringer_death",
    "mob_tier09_dread_phalanx", "mob_tier10_hellhound", "mob_tier11_void_cultist",
    "mob_tier12_obsidian_colossus", "mob_tier13_nuke_bomber", "mob_tier14_shadow_stalker",
    "mob_tier15_solar_archon", "mob_tier16_avatar_oblivion", "mob_tier17_void_lord",
    "mob_tier18_inferno_archdemon",
)
NAMES = [f"{name}.png" for name in FRAMES]


def collect(folder):
    return {name: (folder / name).read_bytes() for name in NAMES if (folder / name).is_file()}


def compile_archive(history, latest):
    base = collect(ROOT / "assets/sprites")
    first = collect(history / "v1/assets/sprites")
    second = collect(history / "v2/assets/sprites")
    if set(first) != set(NAMES[-9:]) or (base | first) != second or len(second) != len(NAMES):
        raise ValueError("Unverified v1 reconstruction: expected 9 documented overrides on Theatre = v2")
    frames = {1: base | first, 2: second}
    for version in range(3, 9):
        frames[version] = collect(history / f"v{version}/assets/sprites")
    if latest:
        frames[9] = collect(latest / "assets/sprites")

    references = {}
    payload = bytearray()

    def register(data):
        if data is None:
            return None
        if data not in references:
            if data[:16] != b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" or len(data) > 1024 * 1024:
                raise ValueError("Expected a PNG smaller than 1 MiB")
            w, h = struct.unpack(">II", data[16:24])
            if not (0 < w <= 256 and 0 < h <= 256):
                raise ValueError(f"Unsupported PNG dimensions: {w} x {h}")
            references[data] = [len(payload), len(data), zlib.crc32(data)]
            payload.extend(data)
        return references[data]

    records = []
    for version, sprites in frames.items():
        if set(sprites) != set(NAMES):
            raise ValueError(f"Incomplete v{version}: {sorted(set(NAMES) - set(sprites))}")
        record = {"version": version, "frames": [register(sprites[n]) for n in NAMES]}
        for variant in ("portraits", "hurt"):
            variants = collect(latest / variant) if version == 9 else {}
            if variants:
                record[variant] = [register(variants.get(n)) for n in NAMES]
            if version == 9:
                print(f"v9 {variant}: {len(variants)}")
        records.append(record)

    index = json.dumps(records, separators=(",", ":")).encode("ascii")
    header = struct.pack("<8sII", b"MOBSET01", len(index), zlib.crc32(index))
    result = header + index + payload
    if len(result) > 32 * 1024 * 1024:
        raise ValueError("Archive exceeds runtime limit")
    print(f"{len(records)} versions, {len(references)} unique PNGs, {len(result)} bytes")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("history", type=Path, help="Cabaret history containing v1, ..., v8")
    parser.add_argument("--latest", type=Path, help="Completed v9-art, with assets/sprites/, portraits/, hurt/")
    parser.add_argument("--output", type=Path, default=ROOT / "assets/mob_packs.bin")
    args = parser.parse_args()
    args.output.write_bytes(compile_archive(args.history, args.latest))


if __name__ == "__main__":
    main()
