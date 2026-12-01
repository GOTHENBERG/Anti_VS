"""Check compile-time assets and the minimum runtime resource sets."""

import hashlib
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
RUNTIME_GROUPS = {
    "шрифты": ("assets/fonts/GameFont-Regular.ttf", "assets/fonts/GameFont-Bold.ttf"),
    "графика": ("assets/sprites/mob_skeleton_white.png", "assets/tiles/floor_dungeon_plain.png"),
    "музыка": ("assets/audio/playlist/playlist.json",),
    "политики": ("models/boss_policy.json", "models/director_policy.json"),
}


def main():
    output = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT)
    tracked = set(output.decode("utf-8").split("\0"))
    required = {path for group in RUNTIME_GROUPS.values() for path in group}
    for source in (ROOT / "src").rglob("*.rs"):
        for name in re.findall(r'include_bytes!\(\s*"([^"]+)"\s*\)', source.read_text(encoding="utf-8-sig")):
            required.add((source.parent / name).resolve().relative_to(ROOT).as_posix())
    missing = sorted(path for path in required if path not in tracked or not (ROOT / path).is_file())
    if missing:
        raise SystemExit("Отсутствуют обязательные ресурсы в Git или на диске:\n" + "\n".join(missing))

    pngs = sorted(path for path in tracked if path.startswith("assets/") and path.endswith(".png"))
    contents = Counter(hashlib.sha256((ROOT / path).read_bytes()).digest() for path in pngs)
    print(f"Проверено обязательных ресурсов: {len(required)}. PNG: {len(pngs)}, уникальных: {len(contents)}.")


if __name__ == "__main__":
    # CI redirects output on Windows, where the default encoding can be cp1252.
    # Keep Russian diagnostics (including missing asset paths) readable on both streams.
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    main()
