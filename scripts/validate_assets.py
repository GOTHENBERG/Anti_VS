"""Inventory and verify the resources a clean checkout builds and ships."""

import argparse
import ast
import hashlib
import io
import json
import re
import struct
import subprocess
import wave
import zlib
from collections import Counter, defaultdict
from pathlib import Path, PurePosixPath


ROOT = Path(__file__).resolve().parents[1]
MANIFEST = "data/assets_manifest.json"
PLAYLIST = "assets/audio/playlist/playlist.json"
PRIMARY_FONTS = {"assets/fonts/GameFont-Bold.ttf", "assets/fonts/GameFont-Regular.ttf"}
TEXT_EXTENSIONS = {".json", ".md", ".txt"}
NOTICE_NAMES = ("LICENSE", "LICENCE", "NOTICE", "COPYING", "OFL", "CREDITS", "ATTRIBUTION")
ASSET_LITERAL = re.compile(r'"(assets/[^"\n]+)"')


def git_paths(*prefixes):
    data = subprocess.check_output(["git", "ls-files", "-z", "--", *prefixes], cwd=ROOT)
    return {name for name in data.decode("utf-8").split("\0") if name}


def read_text(path):
    return (ROOT / path).read_text(encoding="utf-8-sig")


def asset_payload(path, data):
    text = Path(path).suffix.lower() in TEXT_EXTENSIONS or Path(path).name.upper().startswith(NOTICE_NAMES)
    return ("lf", data.replace(b"\r\n", b"\n")) if text else ("bytes", data)


def discover_consumers():
    consumers = defaultdict(list)
    expanded_patterns = set()
    texture_loader = "src/render/textures.rs"
    textures = read_text(texture_loader)

    def record(path, source, consumer, scope, required, filter=None, frame=None):
        consumers[path].append(
            {
                "source": source,
                "consumer": consumer,
                "scope": scope,
                "required": required,
                "filter": filter,
                "frame": frame,
            }
        )

    # The runtime declares filtering at the call site and uses separate files
    # for the three animated groups. Keep the loader as the authority for frame counts.
    filters = {
        name: value.lower()
        for name, value in re.findall(r"let (\w+) = FilterMode::(Nearest|Linear);", textures)
    }
    for texture, loader, path, argument in re.findall(
        r'let (\w+) = (load_filtered|load_mob)\("(assets/[^"]+)", (\w+)[,)]', textures
    ):
        required = not path.endswith("_square_transparent.png")
        record(path, texture_loader, texture, "runtime", required,
               "nearest" if loader == "load_mob" else filters[argument])
    for group, count_text, loader, pattern, argument in re.findall(
        r'let mut (\w+) = Vec::new\(\);\s*for i in 0\.\.(\d+) \{\s*'
        r'if let Some\(t\) = (load_filtered|load_mob|load_knight)\(&format!\("(assets/[^"]+)"[^)]*\), (?:&mut )?(\w+)',
        textures,
    ):
        count = int(count_text)
        expanded_patterns.add((texture_loader, pattern))
        for index in range(count):
            path = pattern.format(index, i=index)
            frame = {"group": group, "index": index, "count": count, "layout": "separate"}
            record(path, texture_loader, group, "runtime", True,
                   "nearest" if loader in ("load_mob", "load_knight") else filters[argument], frame)

    # Historical sprite releases are packed once; no scratch directories or executables ship.
    record("assets/mob_packs.bin", "src/render/textures/packs.rs", "Catalog::open", "runtime", True,
           "nearest")

    audio_loader = "src/audio.rs"
    audio = read_text(audio_loader)
    playlist_paths = set()
    for path in ASSET_LITERAL.findall(audio):
        if path.startswith("assets/audio/playlist/"):
            playlist_paths.add(path)
            record(path, audio_loader, "AudioManager::load_playlist", "runtime", True)
        else:
            consumer = "AudioManager::load_playlist" if path.endswith("/music_battle.ogg") else "AudioManager::load_sfx"
            record(path, audio_loader, consumer, "runtime", False)
    descriptor = "assets/audio/playlist"
    titles = json.loads(read_text(PLAYLIST))
    declared = {f"{descriptor}/{entry['file']}" for entry in titles}
    if declared != playlist_paths or len(titles) != len(declared):
        raise ValueError("Playlist metadata and audio loader list different tracks")
    record(PLAYLIST, audio_loader, "playlist metadata", "support", True)

    font_loader = "src/render/font.rs"
    font = read_text(font_loader)
    for pack in ("heading_paths", "text_paths"):
        paths = re.search(rf"let {pack} = \[(.*?)\];", font, re.DOTALL).group(1)
        for path in ASSET_LITERAL.findall(paths):
            record(path, font_loader, pack, "runtime", path in PRIMARY_FONTS, "linear")

    # Fail for new Rust asset literals outside the supported loader forms.
    # This also prevents a new dynamic filename from being silently omitted.
    for source in sorted((ROOT / "src").rglob("*.rs")):
        source_path = source.relative_to(ROOT).as_posix()
        content = source.read_text(encoding="utf-8-sig")
        for name in re.findall(r'include_bytes!\(\s*"([^"]+)"\s*\)', content):
            path = (source.parent / name).resolve().relative_to(ROOT).as_posix()
            record(path, source_path, "include_bytes!", "build", True)
        for path in ASSET_LITERAL.findall(content):
            # QA uses the pack as a directory marker, not another asset loader.
            if source_path == "src/qa/mod.rs" and path == "assets/mob_packs.bin":
                continue
            if "{" in path and (source_path, path) in expanded_patterns:
                continue
            if path in consumers and any(entry["source"] == source_path for entry in consumers[path]):
                continue
            raise ValueError(f"Unmapped loader path {source_path}: {path}")

    return consumers


def generator_literals(script, binding):
    """Read declared output names without importing Pillow or running a generator."""
    tree = ast.parse(read_text(f"scripts/{script}.py"))
    for node in tree.body:
        if isinstance(node, ast.Assign):
            targets = node.targets
        elif isinstance(node, ast.AnnAssign):
            targets = [node.target]
        else:
            continue
        if any(isinstance(target, ast.Name) and target.id == binding for target in targets):
            return {
                value.value
                for value in ast.walk(node.value)
                if isinstance(value, ast.Constant) and isinstance(value.value, str)
                and value.value.endswith(".png")
            }
    raise ValueError(f"Missing {binding} output declaration in {script}")


def discover_generators():
    writers = defaultdict(list)

    def register(script, names, directories):
        for directory in directories:
            for name in names:
                writers[f"assets/{directory}/{name}"].append(f"scripts/{script}.py")

    def family(script, directories, binding="GENERATORS"):
        register(script, generator_literals(script, binding), directories)

    for name in ("knight", "dark_knight", "archmage", "rogue"):
        frames = [f"{name}_{anim}_{frame}.png" for anim in ("idle", "walk") for frame in (*range(4), "strip")]
        directories = ["heroes", "sprites"] if name == "knight" else ["heroes"]
        register("generate_bosses", frames, directories)
    register("generate_bosses", ["boss_downed.png"], ["heroes"])

    horde_source = read_text("scripts/generate_horde.py")
    names = {name for name in re.findall(r'"(mob_[^"]+\.png)"', horde_source) if "{" not in name}
    names.update(f"mob_hound_{frame}.png" for frame in range(4))
    register("generate_horde", names, ["mobs", "sprites", "monsters/horde"])
    family("generate_legion", ["mobs", "sprites", "monsters/legion"])
    family("generate_titans", ["mobs", "sprites", "titans"])
    family("generate_structures", ["structures", "environment", "sprites"])
    family("generate_tiles", ["tiles", "sprites"])
    family("generate_weapons", ["icons", "icons/weapons"])
    family("generate_missing_weapons", ["icons", "icons/weapons"])
    evolutions = generator_literals("generate_evolutions", "GENERATORS")
    relic_aliases = generator_literals("generate_evolutions", "RELIC_ICON_NAMES")
    register("generate_evolutions", evolutions, ["icons/evolutions"])
    register("generate_evolutions", evolutions - relic_aliases, ["icons"])
    for binding, directory in (
        ("BASIC_PASSIVES", "passives"), ("LEGENDARY_RELICS", "legendary"), ("LIMIT_BREAK_PERKS", "limit_break")
    ):
        family("generate_passives", ["icons", f"icons/{directory}"], binding)
    for binding, directory in (("PROJECTILES", None), ("HAZARDS", "tiles"), ("UI_FRAMES", "ui")):
        family("generate_vfx_ui", ["sprites", directory] if directory else ["sprites"], binding)
    # The Eclipse cut replaces only canonical sheets; older generators still
    # reproduce the historical authoring variants in their own directories.
    for binding in ("SPRITES", "STRUCTURES", "DROPS", "SHOTS", "TILES"):
        directory = "tiles" if binding == "TILES" else "sprites"
        for name in generator_literals("generate_eclipse", binding):
            writers[f"assets/{directory}/{name}"] = ["scripts/generate_eclipse.py"]
    for path in ("assets/sprites/noir_lodges.png", "assets/tiles/noir_walnut.png"):
        writers[path] = ["scripts/generate_lodges.cs"]
    # Only the author's declared SFX bank. Never attribute playlist or fallback music to the generator.
    bank = ast.parse(read_text("scripts/generate_sfx.py"))
    cues = next(ast.literal_eval(n.value) for n in bank.body if isinstance(n, ast.Assign)
                and any(isinstance(t, ast.Name) and t.id == "CUES" for t in n.targets))
    register("generate_sfx", cues, ["audio"])
    register("gen_flow", ["flow_field.npz", "flow_field.png", "u_raw.bin", "v_raw.bin"], ["flow"])
    return writers


def asset_format(path, data):
    extension = Path(path).suffix.lower()
    if extension == ".png":
        if data[:16] != b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" or len(data) < 33:
            raise ValueError(f"Invalid PNG header: {path}")
        width, height, bits, color = struct.unpack(">IIBB", data[16:26])
        return "png", {"width": width, "height": height, "bit_depth": bits, "color_type": color}
    if extension == ".ogg":
        if data[:4] != b"OggS" or len(data) < 28 or data[28:35] != b"\x01vorbis":
            raise ValueError(f"Invalid Ogg Vorbis identification packet: {path}")
        return "ogg-vorbis", {}
    if extension == ".wav":
        with wave.open(io.BytesIO(data)) as audio:
            return "wav-pcm", {"channels": audio.getnchannels(), "sample_rate_hz": audio.getframerate()}
    if extension == ".ttf":
        formats = {b"\x00\x01\x00\x00": "truetype", b"OTTO": "opentype"}
        if data[:4] not in formats:
            raise ValueError(f"Invalid font header: {path}")
        return formats[data[:4]], {}
    if extension == ".npz":
        if data[:4] != b"PK\x03\x04":
            raise ValueError(f"Invalid NPZ header: {path}")
        return "numpy-npz", {}
    if path == "assets/mob_packs.bin":
        if len(data) < 16 or len(data) > 32 << 20 or data[:8] != b"MOBSET01":
            raise ValueError("Invalid mob pack header")
        length, crc = struct.unpack_from("<II", data, 8)
        index = data[16:16 + length]
        if length > 262144 or crc != zlib.crc32(index):
            raise ValueError("Corrupt mob pack index")
        packs = json.loads(index)
        previous = 0
        payload = memoryview(data)[16 + length:]
        for record in packs:
            if not previous < record["version"] <= 255:
                raise ValueError("Unordered mob pack version")
            previous = record["version"]
            for field in ("frames", "portraits", "hurt"):
                if field != "frames" and field not in record:
                    continue
                if len(record[field]) != 21:
                    raise ValueError(f"Incorrect frame count: {field}")
                for ref in record[field]:
                    if ref is None and field != "frames":
                        continue
                    offset, size, check = ref
                    blob = payload[offset:offset + size]
                    if offset < 0 or not 33 <= size <= 1048576 or len(blob) != size or zlib.crc32(blob) != check:
                        raise ValueError("Corrupt mob sprite reference")
                    _, shape = asset_format("sprite.png", blob)
                    if not all(0 < shape[axis] <= 256 for axis in ("width", "height")):
                        raise ValueError("Oversized mob sprite")
        if not packs:
            raise ValueError("No mob artwork")
        return "mob-packs-v1", {"versions": [p["version"] for p in packs]}
    if extension == ".bin":
        if path.endswith("blue_noise_256.bin"):
            if len(data) != 256 * 256:
                raise ValueError(f"Incorrect samples in {path}")
            return "raw-u8", {"width": 256, "height": 256}
        channels = 2 if path.endswith("v_raw.bin") else 1
        if len(data) != 100 * 100 * channels * 4:
            raise ValueError(f"Incorrect samples in {path}")
        return "raw-f32le", {"width": 100, "height": 100, "channels": channels}
    if extension == ".json":
        json.loads(data)
        return "json", {}
    if extension == ".md":
        return "markdown", {}
    return "text", {}


def image_frames(path, uses):
    explicit = next((use["frame"] for use in uses if use["frame"]), None)
    if explicit:
        return explicit
    stem = PurePosixPath(path).stem
    if stem == "noir_lodges":
        return {"group": stem, "count": 17, "layout": "4x4 + shared aperture", "size": [84, 108]}
    if stem == "noir_walnut":
        return {"group": stem, "count": 24, "layout": "4x6", "size": [419, 33]}
    animated = re.fullmatch(r"((?:knight|paladin|archmage|dark_knight|rogue)_(?:idle|walk)|mob_hound)_(strip|[0-3])", stem)
    if animated:
        group, frame = animated.groups()
        if frame == "strip":
            return {"group": group, "index": None, "count": 4, "layout": "horizontal-strip"}
        return {"group": group, "index": int(frame), "count": 4, "layout": "separate"}
    return {"group": stem, "index": 0, "count": 1, "layout": "single"}


def inventory():
    consumers = discover_consumers()
    generators = discover_generators()
    tracked = git_paths("assets", "data")
    known_paths = {p for p in tracked if p.startswith("assets/")}
    # Record producers whose outputs are deliberately absent from the repository as authoring entries.
    paths = sorted(known_paths | consumers.keys() | generators.keys())
    entries = []
    for path in paths:
        uses = consumers[path]
        notice = PurePosixPath(path).name.upper().startswith(NOTICE_NAMES)
        scope = uses[0]["scope"] if uses else ("support" if notice else "source")
        required = any(use["required"] for use in uses)
        present = path in tracked and (ROOT / path).is_file()
        if required and not present:
            raise ValueError(f"Required asset missing from Git or checkout: {path}")
        if path in tracked and not present:
            raise ValueError(f"Tracked asset missing from checkout: {path}")
        if uses and (ROOT / path).is_file() and path not in tracked:
            raise ValueError(f"Runtime asset must be tracked or absent: {path}")
        hash_mode, payload = asset_payload(path, (ROOT / path).read_bytes() if present else b"")
        fmt, information = asset_format(path, payload) if present else (Path(path).suffix.lstrip("."), {})
        frame = image_frames(path, uses) if fmt == "png" else None
        if frame and frame["layout"] == "horizontal-strip" and present and information["width"] % frame["count"]:
            raise ValueError(f"Animation strip width is not divisible by frame count: {path}")
        entries.append(
            {
                "path": path,
                "scope": scope,
                "required": required,
                "present": present,
                "ship": scope in {"runtime", "support"} and present,
                "size": len(payload) if present else None,
                "sha256": hashlib.sha256(payload).hexdigest() if present else None,
                "hash_mode": hash_mode,
                "format": fmt,
                **information,
                "filter": uses[0]["filter"] if uses else None,
                "frames": frame,
                "consumers": [f"{use['source']}:{use['consumer']}" for use in uses],
                "generators": generators[path],
                "origin": "generator-output" if generators[path] else "checked-in",
            }
        )
    shots_by_hash = defaultdict(list)
    shots_by_name = defaultdict(list)
    for entry in entries:
        if entry["scope"] == "runtime" and entry["present"]:
            shots_by_hash[entry["sha256"]].append(entry["path"])
            shots_by_name[PurePosixPath(entry["path"]).name].append(entry["path"])
    for entry in entries:
        if entry["scope"] == "source":
            identical = shots_by_hash[entry["sha256"]]
            same_name = shots_by_name[PurePosixPath(entry["path"]).name]
            if identical:
                entry["identical_runtime_paths"] = identical
            elif same_name:
                entry["same_name_runtime_paths"] = same_name

    # The separate package validator resolves the active policy pair through the
    # model contract. Keep tracking validation for the fallback pair in clean CI.
    for role in ("boss", "director"):
        path = f"models/{role}_policy.json"
        if path not in git_paths("models") or not (ROOT / path).is_file():
            raise ValueError(f"Fallback policy missing from Git or checkout: {path}")
    return {"schema_version": 1, "entries": entries}


def changed_entries(expected, actual):
    a = {entry["path"]: entry for entry in expected["entries"]}
    b = {entry["path"]: entry for entry in actual["entries"]}
    return sorted(path for path in a.keys() | b.keys() if a.get(path) != b.get(path))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="Refresh the checked-in manifest after approved assets change")
    args = parser.parse_args()
    actual = inventory()
    encoded = json.dumps(actual, ensure_ascii=False, indent=2) + "\n"
    path = ROOT / MANIFEST
    if args.write:
        path.write_text(encoded, encoding="utf-8", newline="\n")
    else:
        expected = json.loads(read_text(MANIFEST))
        if actual != expected:
            differences = "\n".join(changed_entries(expected, actual))
            raise ValueError(f"{MANIFEST} differs from the checkout. Review the asset changes before --write.\n{differences}")
    counts = Counter(entry["scope"] for entry in actual["entries"])
    shipped = sum(entry["ship"] for entry in actual["entries"])
    print(f"Verified {len(actual['entries'])} asset paths ({dict(counts)}); {shipped} shipped.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, AttributeError) as error:
        raise SystemExit(str(error))
