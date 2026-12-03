"""Build and verify the release ZIP from the asset contract and active model generation."""

import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import tempfile
from zipfile import ZIP_DEFLATED, BadZipFile, ZipFile


ROOT = Path(__file__).resolve().parents[1]
ASSET_MANIFEST = "data/assets_manifest.json"
PACKAGE_MANIFEST = "package-manifest.json"
MODEL_FILES = {"boss_policy.json", "director_policy.json", "generation_manifest.json"}
MODEL_METADATA = {"training_log.json", "control_league_report.json"}
DOC_FILES = ("LICENSE", "README.md")
BINARIES = {"Anti_VS", "Anti_VS.exe"}
PREFIX = "Anti_VS/"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def posix_path(name):
    path = PurePosixPath(name)
    require(
        not path.is_absolute()
        and name == path.as_posix()
        and all(
            part not in {".", ".."}
            and not part.endswith((" ", "."))
            and part.split(".")[0].upper() not in {
                "CON", "PRN", "AUX", "NUL", *(f"COM{i}" for i in range(1, 10)),
                *(f"LPT{i}" for i in range(1, 10)),
            }
            and not any(c in ':\\<>|"*?' or ord(c) < 32 for c in part)
            for part in path.parts
        )
        and name != ".",
        f"Invalid release path: {name!r}",
    )
    return path


def digest(data):
    return {"size": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def read(root, name, hash_mode="bytes"):
    data = (root / posix_path(name)).read_bytes()
    if hash_mode == "lf":
        return data.replace(b"\r\n", b"\n")
    require(hash_mode == "bytes", f"Unknown hash mode for {name}: {hash_mode}")
    return data


def list_assets(manifest):
    require(manifest["schema_version"] == 1, "Unsupported asset schema")
    shipped = {}
    for entry in manifest["entries"]:
        if entry["ship"]:
            name = entry["path"]
            require(posix_path(name).parts[0] == "assets", f"Invalid packaged asset: {name}")
            require(entry["present"] and name not in shipped, f"Invalid asset entry: {name}")
            shipped[name] = entry
    require(shipped, "Asset manifest contains no packaged assets")
    return shipped


def run_binary(exe, cwd, args, expected):
    result = subprocess.run(
        [str(exe), *args], cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, timeout=90, encoding="utf-8", errors="replace",
    )
    if result.stdout:
        print(result.stdout, end="")
    require(result.returncode == 0 and expected in result.stdout, f"{args[0]} failed ({result.returncode})")


def verify_zip(archive, destination, asset_bytes, expected_binary=None):
    shipped = list_assets(json.loads(asset_bytes))
    with ZipFile(archive) as package:
        names = package.namelist()
        require(
            len(names) == len({name.casefold() for name in names})
            and all(name.startswith(PREFIX) for name in names),
            "ZIP has duplicate paths or files outside the release root",
        )
        manifest = json.loads(package.read(PREFIX + PACKAGE_MANIFEST))
        require(manifest["schema_version"] == 1, "Unsupported package schema")
        files = manifest["files"]
        require(set(names) == {PREFIX + name for name in files.keys() | {PACKAGE_MANIFEST}},
                "ZIP members differ from package manifest")
        binary = manifest["binary"]
        require(binary in BINARIES, f"Unexpected executable: {binary}")
        mandatory = shipped.keys() | {binary, ASSET_MANIFEST, *DOC_FILES,
                                       *(f"models/{name}" for name in MODEL_FILES)}
        allowed = mandatory | {f"models/{name}" for name in MODEL_METADATA}
        require(mandatory <= files.keys() <= allowed, "ZIP contents differ from release contract")
        for name, recorded in files.items():
            path = posix_path(name)
            data = package.read(PREFIX + name)
            actual = digest(data)
            require(actual == recorded, f"ZIP checksum mismatch: {name}")
            if name in shipped:
                entry = shipped[name]
                require(actual["sha256"] == entry["sha256"] and actual["size"] == entry["size"],
                        f"Asset contract mismatch: {name}")
            elif name == ASSET_MANIFEST:
                require(data == asset_bytes, "Packaged asset manifest differs from checkout")
            elif name == binary and expected_binary is not None:
                require(actual == digest(expected_binary.read_bytes()), "Packaged executable differs from build")
            target = destination / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        executable = destination / binary
        executable.chmod(0o755)
        return executable, len(files)


def build(binary, output):
    require(binary.name in BINARIES, f"Unexpected executable name: {binary.name}")
    asset_bytes = read(ROOT, ASSET_MANIFEST, "lf")
    assets = list_assets(json.loads(asset_bytes))
    output.mkdir(parents=True, exist_ok=True)
    archive_name = f"Anti_VS-{'Windows' if binary.suffix == '.exe' else 'Linux'}.zip"
    with tempfile.TemporaryDirectory(prefix=".stage-", dir=output) as raw_stage:
        stage = Path(raw_stage)
        model_dir = stage / "models"
        packaged_binary = stage / binary.name
        shutil.copyfile(binary, packaged_binary)
        packaged_binary.chmod(0o755)
        run_binary(packaged_binary, ROOT, ["--stage-release-models", str(model_dir)], "Release models verified:")

        files = {}
        temporary_zip = stage / archive_name
        with ZipFile(temporary_zip, "w", ZIP_DEFLATED, compresslevel=6) as archive:
            def add(name, data):
                archive.writestr(PREFIX + name, data)
                files[name] = digest(data)

            add(binary.name, packaged_binary.read_bytes())
            add(ASSET_MANIFEST, asset_bytes)
            for name in DOC_FILES:
                add(name, read(ROOT, name, "lf"))
            for path in sorted(model_dir.iterdir()):
                add(f"models/{path.name}", path.read_bytes())
            for name, entry in sorted(assets.items()):
                data = read(ROOT, name, entry["hash_mode"])
                require(digest(data) == {"size": entry["size"], "sha256": entry["sha256"]},
                        f"Asset does not match its manifest: {name}")
                add(name, data)
            manifest = {"schema_version": 1, "binary": binary.name, "files": files}
            archive.writestr(PREFIX + PACKAGE_MANIFEST, json.dumps(manifest, indent=2, sort_keys=True) + "\n")

        verify_zip(temporary_zip, stage / "checked", asset_bytes, packaged_binary)
        os.replace(temporary_zip, output / archive_name)
        os.replace(packaged_binary, output / binary.name)
    print(f"Built {output / archive_name} with {len(files)} verified members and its package manifest")


def verify(archive, expected_binary, render_smoke):
    asset_bytes = read(ROOT, ASSET_MANIFEST, "lf")
    with tempfile.TemporaryDirectory(prefix="anti-vs-verify-") as raw_destination:
        destination = Path(raw_destination).resolve()
        binary, count = verify_zip(archive, destination, asset_bytes, expected_binary)
        run_binary(binary, destination, ["--verify-release-models"], "Release models verified:")
        if render_smoke:
            run_binary(binary, destination, ["--package-smoke"], "Packaged game rendered menu and arena")
    print(f"Verified {count} package members and the executable from a clean extraction")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    pack = commands.add_parser("build")
    pack.add_argument("--binary", required=True, type=Path)
    pack.add_argument("--output", required=True, type=Path)
    check = commands.add_parser("verify")
    check.add_argument("--archive", required=True, type=Path)
    check.add_argument("--expected-binary", type=Path)
    check.add_argument("--render-smoke", action="store_true")
    args = parser.parse_args()
    try:
        if args.command == "build":
            build(args.binary.resolve(), args.output.resolve())
        else:
            verify(args.archive, args.expected_binary, args.render_smoke)
    except (OSError, ValueError, KeyError, BadZipFile, subprocess.SubprocessError) as error:
        parser.exit(1, f"Package {args.command} failed: {error}\n")


if __name__ == "__main__":
    main()
