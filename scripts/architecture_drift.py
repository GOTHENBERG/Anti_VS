"""Draft hosted S01.3 drift gate, not a semantic acceptance gate."""
import argparse
import hashlib
from itertools import product
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
import sys
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[1]
AUDIT = "tools/architecture/audit"
INPUTS = "scripts/architecture-drift-inputs.json"
TOOLCHAIN = "1.99.0"
RUST_COMMIT = "b940084d7eb6a299eb4bfeb8e34901bc051e7ac4"
TARGETS = ("x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu")
RELEASES = ("dev", "release")
ROUTES = ("stock", "lan", "net", "qa")
BITS = tuple("".join(b) for b in product("01", repeat=3))
TESTS = tuple("test_" + t + ".py" for t in (
    "world", "indirect_world", "world_diagnostics", "world_functions",
    "world_phase_now", "world_spatial", "world_structural",
    "world_supplemental", "world_types",
))
STRUCTURAL = ((), ("--pools",), ("--gems-structures",),
              ("--projectiles",), ("--roster-director",))
SCHEMA = ("boss_schema_audit", "mob_schema_audit", "packed_schema_audit")
GUARD = "Build the standalone QA room with --no-default-features --features qa-panel."
HEX = re.compile(r"[0-9a-f]{64}")
OBJ = re.compile(r"[0-9a-f]{40}")

# The 19 RAW digests already consumed by reviewed structural/schema guards.
# A changed verifier pin requires independent review; never learn it from HEAD.
PINS = {
    "docs/DOD_SOA_ECS_INVENTORY.md": ("lf", "f248f137ffe47ff1bfc148d23e0fe77bb6f349bc626f439f1297889d03e5eaa5"),
    "docs/architecture/data.toml": ("lf", "accbbee3f2883786d13977be7c514ea2b1043a36b0bcab04356a7f57dfc1a16b"),
    "src/ai/simulation.rs": ("crlf", "6d1e29a453dea40443507f99cd3d9009ef1e07aefde0dfaa09205c0b7ba67ca4"),
    "src/authority.rs": ("crlf", "38f394ee2b6e2a7d1705e4ed9516a0ce8fe45eaa7792925af72adf12894e0cbe"),
    "src/content/mobs.rs": ("crlf", "17575e2e2f1b7ba9b99f0a2f0661860c0aa91d7d233968f09cda9e04101cf762"),
    "src/content/structures.rs": ("crlf", "13b01a79a772b7a3c111ee926ccdd96d4adba170272b2d3e55976837381206c0"),
    "src/ecs/acid_pools.rs": ("crlf", "27ff1c029446f6e8a4ec573ec69a0bedd153a6399cafba181d57bde6121e47e7"),
    "src/ecs/boss_schema_audit.rs": ("crlf", "002de29b0684615b4e8e8d55df4a431752a502c7c394b1aa87bf3f89018466c0"),
    "src/ecs/bosses.rs": ("crlf", "53e3596873364e643fc863bc1fc9503a40d0282e4fe4ea016bd7e022c2cbdce2"),
    "src/ecs/mob_schema_audit.rs": ("lf", "b0d5cd56825fa16136e9a2033e88bd9c52e93783f52fd498d6fb375e46c105c4"),
    "src/ecs/mobs.rs": ("crlf", "1f5e54c20135b345e827839e649f0ed1e6a47f1bb906d29e1aedcfcdc5d921ec"),
    "src/ecs/packed_schema_audit.rs": ("lf", "2af6759bace4a8c322c1a69cc53e04a2edee1d7205a43f94654853a6ad69ed63"),
    "src/ecs/systems/combat.rs": ("crlf", "a08aaa17cea92f92a81a5880dfa837eb35afbadcb4e2685c2dd97fc4b1583f88"),
    "src/ecs/systems/coop.rs": ("crlf", "f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53"),
    "src/ecs/systems/movement.rs": ("crlf", "4abdb73b29f1c024dcd2493a8d417ab12a9435f8968127003b44f35f698fe8ce"),
    "src/ecs/systems/skills.rs": ("crlf", "1f81a4d45a1f27c00f4a14ca9d6b64c001be571a233f54dae5d9e8ef406a8b64"),
    "src/ecs/table.rs": ("crlf", "f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2"),
    "src/ecs/world.rs": ("crlf", "2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff"),
    "src/play_scene.rs": ("crlf", "003ace4a745bd386922e4980b17b09df4335a1165b3e01ad79ee73e429ade181"),
}
# Exact canonical LF and audited CRLF bytes for previously unchanged public sources.
PUBLIC_LF_PAIRS = {
    "src/ai/neural_net.rs": ("06ea858dbe3efc35689f94428d08eef308889e6942536ca42eaa2f3c358b002a", "858ddd3fd5a664caf8f90a952ad1f3ae2145407e2349981ce54f58e7d3c99946"),
    "src/core/crowd.rs": ("56cb2de0084ab9611fa847f1b9ff963a95e28778c081aee367872d69e7cc5861", "5e5650cb9e05b4bb188d95aa931cad314d3d64121bc4b1fabd83b42be5a7950b"),
    "src/core/mod.rs": ("37d0186c348c072fb1272a3ec107c3bd71395f26314a9fb2d41cd82b6267f1ce", "71db0ddf44a3cfe4b039835c773974c3298bbd68cd3ec60e3b0a1ccbb34b3981"),
    "src/core/random.rs": ("2f124435beafa4bf455ae5a42c33fbbb8264cabfd56741265f5e81b43314efcf", "a8d4da9a5ab3e609a6df4594124df4d844316e699011b2d9a9c980f28d08518d"),
    "src/core/spatial_grid.rs": ("14485ab4ba26ea58b73ad632e3c22ee0fd5d46b9f60b1b9ecc4bd4dafbf26092", "2f9abeb0c6d99bb06592e2b49c8efe3b4d4392657812f0bead9d61b1d4803d68"),
    "src/core/time.rs": ("e6e764ca6cf54320cc1eb4eac6ff2f5df7076d95cfaead07e485623db9e1364b", "0a980ec843afb61eb3a9595e23238f876043166718e7ccff5de707b6baa1147d"),
    "src/ecs/black_holes.rs": ("03192f80947d33f0ec3b76b30f99798ad355b23e1bf5ee3fcc61bdf021805717", "bc39bc0b039af10f45e9ec61d7028b5510724e1e71e50cb667fe7f9c57d1f452"),
    "src/ecs/components/combat.rs": ("c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2", "48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4"),
    "src/ecs/components/inventory.rs": ("3a666c98b28e886166577c01fa2c443f4a80ac6fc182504f4abb812b6d68ef9e", "a7b0100968dba8eff1445492635d1ffd677f4c3f91b5d0a3968a1f3f4bdf29a7"),
    "src/ecs/gems.rs": ("604f554bca3128a7fd6c30be3fa24aa081ea6ddb74b4ae7cee8c8f059e8ee336", "2eb0660af48842502c41504df204da67ab6f2cdb2b12b8ff8c851f05a8fa8f2c"),
    "src/ecs/projectiles.rs": ("530c750c2b5ebb2006c20623fcb565663406b1fa5c4b1ab6dca36c98d04d9cae", "2b0e59ad1947fa63a0e1b8efc5f67b609a863bc1496151e7131c68c77205f9c1"),
    "src/ecs/structures.rs": ("bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985", "fd4d1b4b245fb16b6106e7e36ff2b44bdff521d320d96f7cdf8780523a9aa04c"),
    "src/ecs/systems/tick.rs": ("3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618", "541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18"),
    "src/network/window_service.rs": ("119c11db38d7139a4d8f60a3cd4c962123dfd0d337e9f15760b0a3e970738cfa", "a0d1a4e389e13ea833b18954841dbb00b3abe866ccb6f83bde9d1012af0a636f"),
    "src/simulation_lib.rs": ("5cc8ef33e06cc312b508e5fa86408fc90e6f2d15572290c77c5b9c55186c410e", "309454f1ad1d8278bc86d76920c5cc090c8d72d373c5036188bb3ebae6055a7d"),
}
# Changed content: select only the approved new LF session or its exact CRLF identity.
SESSION = "src/network/session.rs"
SESSION_SHA = ("dda2102d51b45724025915c9a16ab1e3c240e9e0baa3afdfcc2d0d5483836eec", "23b4362843dd65e8588fbb17225b66def580e9d18b1722826dbaec8442893fc3")
PINS.update({name: ("crlf", audit) for name, (_, audit) in PUBLIC_LF_PAIRS.items()})
PINS[SESSION] = ("crlf", SESSION_SHA[1])
MAX_FILE = 8 * (1 << 20)
MAX_SNAPSHOT = 64 * (1 << 20)
DOS_NAME = re.compile(r"(?i)(?:CON|PRN|AUX|NUL|COM[0-9]|LPT[0-9])(?:\..*)?")

BASE = {
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "sim/Cargo.toml",
    ".gitattributes", ".github/workflows/ci.yml", "scripts/architecture_drift.py",
    "assets/flow/v_raw.bin", "data/blue_noise_256.bin", "src/network/fixtures/n1_v1_populated.hex",
    "docs/DOD_SOA_ECS_EXECPLAN.md", "docs/DOD_SOA_ECS_INVENTORY.md",
    *(f"docs/architecture/{f}" for f in (
        "data.toml", "systems.toml", "s01-3-macros.json", "world-access.txt", "world-masks.tsv",
        "world-effects.toml", "world-effects.tsv", "world-functions.tsv",
        "world-structural.tsv", "world-types.toml", "world-types.tsv", "world-indirect.toml",
    )),
    *(f"src/ecs/{f}.rs" for f in SCHEMA),
    *(f"{AUDIT}/{f}" for f in (
        ".gitattributes", "Cargo.toml", "Cargo.lock", "check_world.py", "collect_world.py",
        "world_driver.rs", "structural_driver.rs", "examples/check_macros/reviewed.json",
        *TESTS, *(f"examples/{f}.rs" for f in (
            "check_cfg", "check_types", "check_macros", "boss_registry",
            "check_indirect", "structural_membership",
        )),
    )),
}


class DriftError(Exception):
    pass


def require(ok, why):
    if not ok:
        raise DriftError(why)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def unique_object(pairs):
    out = dict(pairs)
    require(len(out) == len(pairs), "duplicate JSON key")
    return out


def read_json(path):
    return json.loads(path.read_bytes(), object_pairs_hook=unique_object)


def read_git(*args):
    return subprocess.check_output(("git", "--no-optional-locks", "--no-replace-objects", *args),
                                   cwd=ROOT, stderr=subprocess.DEVNULL)


def compiler_identity(result, target):
    meta = {
        key: val for line in result.splitlines()[1:]
        if ": " in line for key, val in [line.split(": ", 1)]
    }
    require(meta.get("host") == target, "runner is not the selected native target")
    require(meta.get("release") == TOOLCHAIN and meta.get("commit-hash") == RUST_COMMIT,
            "pinned compiler identity differs")
    return {"release": TOOLCHAIN, "commit": RUST_COMMIT, "host": target}



def path_parts(name):
    p = PurePosixPath(name)
    require(type(name) is str and re.fullmatch(r"[A-Za-z0-9._/-]+", name)
            and p.as_posix() == name and not p.is_absolute() and bool(p.parts)
            and all(part not in ("..", ".") and part.casefold() != ".git"
                    and not part.endswith(".") and not DOS_NAME.fullmatch(part)
                    for part in p.parts), "invalid reviewed input path")
    return p.parts


def reject_aliases(files):
    spellings = {}
    for name in files:
        parts = path_parts(name)
        for i in range(1, len(parts) + 1):
            prefix = "/".join(parts[:i])
            require(spellings.setdefault(prefix.casefold(), prefix) == prefix,
                    "case-colliding snapshot path or parent")
            require(i == len(parts) or prefix not in files, "input also used as directory")


def plain(entry, directory=False):
    st = entry.lstat()
    mode = stat.S_ISDIR if directory else stat.S_ISREG
    require(mode(st.st_mode) and not getattr(st, "st_file_attributes", 0) & 0x400,
            "snapshot path is not a plain file/directory; links and reparse points are refused")
    if not directory:
        require(st.st_nlink == 1, "snapshot file has more than one hard link")
    return st


def pure_dir(root):
    require(root.is_absolute(), "snapshot root must be absolute")
    for p in (*reversed(root.parents), root):
        plain(p, directory=True)


def check_leaf(root, name):
    parts = path_parts(name)
    for i in range(1, len(parts)):
        plain(root.joinpath(*parts[:i]), directory=True)
    file = root.joinpath(*parts)
    plain(file)
    require(file.resolve(strict=True) == file, "snapshot path aliases another file")
    return file


def checked_checkout(checkout_sha):
    pure_dir(ROOT)
    plain(ROOT / ".git", directory=True)
    owner = read_git("rev-parse", "--show-toplevel", "--absolute-git-dir").decode("utf-8").splitlines()
    require(len(owner) == 2 and Path(owner[0]).resolve() == ROOT and Path(owner[1]).resolve() == ROOT / ".git",
            "not the owned runner checkout")
    require(not read_git("status", "--porcelain=v1", "--untracked-files=normal"),
            "architecture checkout is not clean")
    head = read_git("rev-parse", "--verify", "HEAD").decode().strip()
    tree = read_git("rev-parse", "--verify", "HEAD^{tree}").decode().strip()
    require(head == checkout_sha and OBJ.fullmatch(head) and OBJ.fullmatch(tree), "wrong event checkout")
    return head, tree


def approved_checkout(checkout_sha):
    head, tree = checked_checkout(checkout_sha)
    require(tree == os.environ.get("S013_APPROVED_TREE"), "tree not separately approved")
    return head, tree


def tree_entries(tree):
    entries = {}
    for row in read_git("ls-tree", "-r", "-z", "--full-tree", tree).split(b"\0")[:-1]:
        prefix, name = row.split(b"\t", 1)
        mode, kind, oid = prefix.decode("ascii").split(" ")
        key = name.decode("utf-8")
        require(key not in entries and OBJ.fullmatch(oid), "malformed Git tree")
        entries[key] = (mode, kind, oid)
    return entries


def require_scope(files, entries):
    require(BASE <= files.keys() and files.keys() <= entries.keys(), "missing approved or tracked architecture input")
    source = {
        f for f in entries if (f.startswith(("src/", "sim/")) and f.endswith(".rs"))
        or (f.startswith(AUDIT + "/") and f.endswith((".py", ".rs")))
    }
    require(source <= files.keys(), "compiler/audit input missing from reviewed manifest")


def read_blobs(entries, names):
    """Read only exact tracked regular objects into bounded private bytes."""
    names = sorted(names)
    require(0 < len(names) <= 768, "unreviewed snapshot size")
    for name in names:
        require(name in entries and entries[name][0] in ("100644", "100755")
                and entries[name][1] == "blob", "non-regular or untracked Git input")
        check_leaf(ROOT, name)  # do not read checkout contents or follow reparse points
    blobs = {}
    total = 0
    git = ["git", "--no-optional-locks", "--no-replace-objects", "cat-file", "--batch"]
    with subprocess.Popen(git, cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL) as child:
        try:
            for name in names:
                oid = entries[name][2].encode("ascii")
                child.stdin.write(oid + b"\n")
                child.stdin.flush()
                header = child.stdout.readline(128).split()
                require(len(header) == 3 and header[:2] == [oid, b"blob"] and header[2].isdigit(),
                        "unexpected Git blob header")
                size = int(header[2])
                total += size
                require(size <= MAX_FILE and total <= MAX_SNAPSHOT, "architecture snapshot exceeds bounded size")
                raw = child.stdout.read(size)
                require(len(raw) == size and child.stdout.read(1) == b"\n", "truncated Git blob")
                require(hashlib.sha1(b"blob " + str(size).encode() + b"\0" + raw).hexdigest().encode() == oid,
                        "canonical Git object identity differs")
                blobs[name] = raw
            child.stdin.close()
            require(not child.stdout.read(1) and child.wait() == 0, "unexpected data after Git inputs")
        except BaseException:
            if child.poll() is None:
                child.kill()  # only this owned cat-file child
            raise
    return blobs


def frozen_manifest(raw):
    require(sha(raw) == os.environ.get("S013_APPROVED_MANIFEST"), "manifest not separately approved")
    return parse_manifest(raw)


def parse_manifest(raw):
    document = json.loads(raw, object_pairs_hook=unique_object)
    require(type(document) is dict and set(document) == {"version", "canonical_sha256", "audit_sha256", "tests"}
            and type(document["version"]) is int and document["version"] == 2,
            "unreviewed architecture input manifest schema")
    before, after, tests = document["canonical_sha256"], document["audit_sha256"], document["tests"]
    reviewed_test_inventory(tests)
    require(type(before) is dict and type(after) is dict and before.keys() == after.keys()
            and set(PINS) <= before.keys() and INPUTS not in before, "canonical/audit input sets disagree")
    require(all(before[name] == pair[0] for name, pair in PUBLIC_LF_PAIRS.items()),
            "named public LF source digest drift")
    require(before[SESSION] in SESSION_SHA, "changed session source digest drift")
    reject_aliases(before)
    for name in before:
        require(all(type(d) is str and HEX.fullmatch(d) for d in (before[name], after[name])),
                "malformed snapshot digest")
        require(after[name] == (PINS[name][1] if name in PINS else before[name]),
                "postimage digest not a reviewed pin or unchanged input")
    return before, after, tests


def pin_bytes(raw, eol):
    require(eol in ("lf", "crlf"), "unknown pin line ending")
    require(b"\0" not in raw and raw.endswith(b"\n"), "binary or incomplete raw pin input")
    try:
        raw.decode("utf-8", errors="strict")
    except UnicodeDecodeError:
        raise DriftError("raw pin input is not UTF-8") from None
    n = raw.count(b"\n")
    crlf = raw.count(b"\r\n")
    lf = raw.replace(b"\r\n", b"\n")
    require(crlf in (0, n) and b"\r" not in lf, "mixed/bare line ending in raw pin input")
    return lf if eol == "lf" else lf.replace(b"\n", b"\r\n")


def plan_snapshot(blobs, before, after):
    require(blobs.keys() == before.keys() == after.keys(), "exact pre/post input paths differ")
    out = {}
    for name, raw in blobs.items():
        require(sha(raw) == before[name], "canonical Git blob digest drift")
        value = pin_bytes(raw, PINS[name][0]) if name in PINS else raw
        require(sha(value) == after[name], "audit postimage digest drift")
        out[name] = value
    return out


def snapshot_digest(values):
    return sha(json.dumps(values, sort_keys=True, separators=(",", ":")).encode())


def validate_materialized(root, after, entries):
    pure_dir(root)
    files = set()
    dirs = {"/".join(path_parts(name)[:i]) for name in after for i in range(1, len(path_parts(name)))}
    def walk(folder):
        for item in folder.iterdir():
            key = item.relative_to(root).as_posix()
            require(key in after or key in dirs, "extra path in audit copy")
            if key in dirs:
                plain(item, directory=True)
                walk(item)
            else:
                f = check_leaf(root, key)
                limit = plain(f).st_size
                require(limit <= MAX_FILE, "audit copy file exceeds bounded size")
                with f.open("rb") as stream:
                    raw = stream.read(MAX_FILE + 1)
                require(sha(raw) == after[key], "materialized audit bytes drift")
                if os.name != "nt":
                    require(bool(plain(f).st_mode & 0o111) == (entries[key][0] == "100755"),
                            "materialized Git mode differs")
                files.add(key)
    walk(root)
    require(files == after.keys(), "missing files in audit copy")


def materialize(root, planned, after, entries):
    pure_dir(root.parent)
    root.mkdir(exist_ok=False)
    for name in sorted(planned):
        parts = path_parts(name)
        for i in range(1, len(parts)):
            folder = root.joinpath(*parts[:i])
            folder.mkdir(exist_ok=True)
            plain(folder, directory=True)
        file = root.joinpath(*parts)
        with file.open("xb") as stream:
            stream.write(planned[name])
        if os.name != "nt":
            file.chmod(0o755 if entries[name][0] == "100755" else 0o644)
        check_leaf(root, name)
    validate_materialized(root, after, entries)


RUST_CASE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*")
PY_CASE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*){2,}")
SUITE_PATH = r"(?:src|examples|tests|benches)/[A-Za-z0-9_./-]+\.rs"
RUNNING_SUITE = re.compile(r" +Running (?:unittests )?(" + SUITE_PATH + r") \([^\r\n]+\)")
RUNNING_CASES = re.compile(r"running (\d+) tests?")
CASE_OUTCOME = re.compile(r"test (" + RUST_CASE.pattern + r") \.\.\. (ok|FAILED|ignored(?:, .*)?)")
SUITE_SUMMARY = re.compile(r"test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; "
                           r"(\d+) measured; (\d+) filtered out; finished in \d+(?:\.\d+)?s")
REQUIRED_RUST_SUITES = {"src/main.rs", *(f"examples/{name}.rs" for name in (
    "boss_registry", "check_cfg", "check_indirect", "check_macros", "check_types",
    "structural_membership", "world_access",
))}
PY_RESULT_KEYS = {"discovered", "passed", "tests_run", "successful", "loader_errors",
                  "errors", "failures", "skips", "expected_failures", "unexpected_successes"}


def unique_ids(values, pattern):
    return (type(values) is list and all(type(v) is str and pattern.fullmatch(v) for v in values)
            and len(values) == len(set(values)))


def reviewed_test_inventory(tests):
    require(type(tests) is dict and set(tests) == {"rust", "python"}, "no reviewed test inventory")
    rust, py = tests["rust"], tests["python"]
    require(type(rust) is dict and REQUIRED_RUST_SUITES <= rust.keys()
            and all(re.fullmatch(SUITE_PATH, f) and unique_ids(ids, RUST_CASE) for f, ids in rust.items())
            and bool(sum(map(len, rust.values()))), "missing or malformed Rust suite inventory")
    require(unique_ids(py, PY_CASE) and {f.removesuffix(".py") for f in TESTS}
            <= {case.split(".")[0] for case in py}, "missing or malformed Python test inventory")


def verify_rust_tests(log, expected):
    completed, active = {}, None
    for line in log.splitlines():
        if line.lstrip().startswith("Running "):
            m = RUNNING_SUITE.fullmatch(line.replace("\\", "/"))
            require(m is not None and active is None, "unexpected or unfinished Rust test suite header")
            name = m[1]
            require(name in expected and name not in completed, "extra or duplicate Rust test suite")
            active = (name, None, [])
        elif line.startswith("running "):
            m = RUNNING_CASES.fullmatch(line)
            require(m is not None and active is not None and active[1] is None,
                    "missing or malformed Rust test count")
            active = (active[0], int(m[1]), active[2])
        elif line.startswith("test result:"):
            m = SUITE_SUMMARY.fullmatch(line)
            require(m is not None and active is not None and active[1] is not None,
                    "missing or malformed Rust suite summary")
            status = m[1]
            passed, failed, ignored, measured, filtered = map(int, m.groups()[1:])
            name, declared, cases = active
            require(status == "ok" and not (failed or ignored or measured or filtered),
                    "Rust test failure, skip, benchmark or filter is not allowed")
            require(declared == passed == len(cases) and len(cases) == len(set(cases))
                    and set(cases) == set(expected[name]), "Rust suite cases do not match reviewed IDs")
            completed[name] = passed
            active = None
        elif line.startswith("test "):
            m = CASE_OUTCOME.fullmatch(line)
            require(m is not None and active is not None and active[1] is not None,
                    "unattributed or malformed Rust test outcome")
            require(m[2] == "ok", "Rust skipped or failed case is not allowed")
            active[2].append(m[1])
    require(active is None and completed.keys() == expected.keys(),
            "incomplete Rust suite ledger, including zero-test targets")
    return sum(completed.values())


class PythonLedger(unittest.TextTestResult):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.passed = []

    def addSuccess(self, test):
        super().addSuccess(test)
        self.passed.append(test.id())


def test_ids(suite):
    if isinstance(suite, unittest.TestSuite):
        return [case for item in suite for case in test_ids(item)]
    return [suite.id()]


def python_tests(report):
    require(report.is_absolute() and not report.resolve().is_relative_to(ROOT),
            "Python test report must be outside checkout")
    loader = unittest.TestLoader()
    suite = loader.discover(str(ROOT / AUDIT), pattern="test_*.py")
    discovered = test_ids(suite)  # TestSuite clears executed members; take this before run().
    result = unittest.TextTestRunner(verbosity=2, resultclass=PythonLedger).run(suite)
    data = dict(discovered=discovered, passed=result.passed, tests_run=result.testsRun,
                successful=result.wasSuccessful(), loader_errors=len(loader.errors),
                errors=len(result.errors), failures=len(result.failures), skips=len(result.skipped),
                expected_failures=len(result.expectedFailures),
                unexpected_successes=len(result.unexpectedSuccesses))
    with report.open("x", encoding="utf-8") as f:
        json.dump(data, f, sort_keys=True)


def verify_python_tests(outcome, expected):
    require(type(outcome) is dict and outcome.keys() == PY_RESULT_KEYS,
            "missing or malformed Python unittest result")
    require(outcome["successful"] is True and
            all(type(outcome[k]) is int and outcome[k] == 0 for k in (
                "loader_errors", "errors", "failures", "skips", "expected_failures", "unexpected_successes")),
            "Python unittest reported failed, skipped, expected-failure or unexpected-success tests")
    discovered, passed, n = outcome["discovered"], outcome["passed"], outcome["tests_run"]
    require(unique_ids(discovered, PY_CASE) and unique_ids(passed, PY_CASE)
            and type(n) is int and n == len(expected) == len(discovered) == len(passed)
            and set(discovered) == set(passed) == set(expected), "Python unittest IDs differ from reviewed inventory")
    return n


def run(logs, name, cmd, env, checkout):
    print(f"::group::{name}", flush=True)
    log = logs / f"{name}.txt"
    try:
        with log.open("xb") as f:
            result = subprocess.run(cmd, cwd=checkout, env=env, stdout=f, stderr=subprocess.STDOUT)
        require(result.returncode == 0, f"{name} failed (exit {result.returncode}); raw logs not uploaded")
        return log
    finally:
        print("::endgroup::", flush=True)


def profile_names(routes):
    return {f"{mode}-{name}-{bits}" for mode, name, bits in product(RELEASES, routes, BITS)}


def read_rejections(out):
    expected = profile_names(("stock", "net"))
    logs = {p.stem.removeprefix("reject-"): p for p in out.glob("reject-*.jsonl")}
    require(logs.keys() == expected and len(logs) == 32, "missing or extra QA rejection logs")
    for name, p in logs.items():
        events = [json.loads(line) for line in p.read_bytes().splitlines()]
        require(bool(events) and events[-1] == {"reason": "build-finished", "success": False},
                f"expected QA rejection did not fail: {name}")
        errors = [ev for ev in events if ev["reason"] == "compiler-message" and ev["message"]["level"] == "error"]
        require(len(errors) == 2, f"wrong QA diagnostic multiplicity: {name}")
        for event in errors:
            msg = event["message"]
            span = [(Path(s["file_name"].replace("\\", "/")).as_posix(), s["line_start"])
                    for s in msg["spans"] if s["is_primary"]]
            require(event["target"]["name"] == "Anti_VS" and msg["message"] == GUARD
                    and span == [("src/main.rs", 69)], f"unexpected QA rejection: {name}")
    return len(logs)


def matrix_receipt(out, target):
    summary = read_json(out / "summary.json")
    units = read_json(out / "units.json")
    counts = {name: sum(u["profile"] == name for u in units) for name in profile_names(ROUTES)}
    require(type(summary.get("complete")) is bool and summary["complete"] is False,
            "drift-only job requires explicit complete=false; review any semantic contract change separately")
    require(len(counts) == 64 and all(n == 11 for n in counts.values()) and len(units) == sum(counts.values()) == 704,
            "architecture matrix lost or gained compiler units")
    require(all(u["key"]["triple"] == target for u in units), "architecture matrix mixed target triples")
    keys = {json.dumps(u["key"], sort_keys=True, separators=(",", ":")) for u in units}
    require(len(keys) == 416 and summary.get("units") == 704 and summary.get("unique_cfg") == 416,
            "unexpected accepted cfg dimensions")
    require(type(summary.get("sites")) is int and summary["sites"] > 0, "no typed World witness")
    require(read_json(out / "macros.json")["findings"] == [], "unreviewed macro generator")
    rejections = read_rejections(out)
    return dict(profiles=len(counts), dep_info=len(units), cfg=len(keys), rejected_profiles=rejections,
                qa_diagnostics=2 * rejections, world_sites=summary["sites"], semantic_complete=False,
                reconciliation_sha256=sha((out / "summary.json").read_bytes()))


def main():
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--target", choices=TARGETS)
    mode.add_argument("--python-suite-report", type=Path, help=argparse.SUPPRESS)
    parser.add_argument("--jobs", type=int, choices=(1, 2), default=2)
    args = parser.parse_args()
    require(sys.version_info >= (3, 11), "Python 3.11+ required")
    if args.python_suite_report is not None:
        python_tests(args.python_suite_report)
        return
    native(args, approved_checkout, frozen_manifest)


def native(args, checkout, manifest, child_environment=None):
    # The historical CLI always supplies the separately approved policy.
    require(os.environ["GITHUB_EVENT_NAME"] == "pull_request", "wrong event")
    require(Path.cwd() == ROOT, "run from the checkout root")
    head, tree = checkout(os.environ["GITHUB_SHA"])
    entries = tree_entries(tree)
    raw_manifest = read_blobs(entries, (INPUTS,))[INPUTS]
    manifest_digest = sha(raw_manifest)
    before, after, tests = manifest(raw_manifest)
    require_scope(before, entries)
    blobs = read_blobs(entries, before)
    planned = plan_snapshot(blobs, before, after)
    require(checkout(os.environ["GITHUB_SHA"]) == (head, tree), "checkout changed during snapshot")
    require(tomllib.loads(planned["rust-toolchain.toml"].decode("utf-8"))["toolchain"]["channel"] == TOOLCHAIN,
            "rust-toolchain.toml does not match the reviewed compiler")
    cfg = compiler_identity(subprocess.check_output(("rustc", "-Vv"), text=True,
                                                     stderr=subprocess.DEVNULL), args.target)
    temp = Path(os.environ["RUNNER_TEMP"])
    pure_dir(temp)
    outer = temp / "s013-architecture"
    require(not outer.is_relative_to(ROOT), "architecture outputs must be outside checkout")
    outer.mkdir(exist_ok=False)
    audit_copy = outer / "source"
    materialize(audit_copy, planned, after, entries)
    logs = outer / "logs"
    logs.mkdir()
    out = outer / "audit"
    cargo_target = outer / "target"
    env = os.environ.copy() if child_environment is None else child_environment(outer)
    require(not any(k in env for k in ("RUSTC", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER",
                                       "RUSTC_WORKSPACE_WRAPPER", "RUSTC_BOOTSTRAP", "CARGO_BUILD_TARGET",
                                       "CARGO_TARGET_DIR")), "unexpected Cargo/compiler override")
    env.update(CARGO_TARGET_DIR=str(cargo_target), CARGO_NET_OFFLINE="true",
               PYTHONUTF8="1", PYTHONDONTWRITEBYTECODE="1", CARGO_TERM_COLOR="never",
               CARGO_INCREMENTAL="0", GIT_OPTIONAL_LOCKS="0")
    fetch = dict(env, CARGO_NET_OFFLINE="false")
    run(logs, "fetch-pinned-game-dependencies",
        ["cargo", "fetch", "--locked", "--target", args.target], fetch, audit_copy)
    run(logs, "fetch-pinned-audit-dependencies",
        ["cargo", "fetch", "--locked", "--manifest-path", f"{AUDIT}/Cargo.toml"], fetch, audit_copy)
    cargo = ["--locked", "--offline", "-j", str(args.jobs), "--manifest-path", f"{AUDIT}/Cargo.toml"]
    test = run(logs, "rust-audit-tests", ["cargo", "test", *cargo, "--all-targets",
                                         "--", "--format=pretty", "--color=never"], env, audit_copy)
    rust_passed = verify_rust_tests(test.read_text(encoding="utf-8"), tests["rust"])
    run(logs, "audit-examples", ["cargo", "build", *cargo, "--example", "structural_membership",
                                 "--example", "check_indirect"], env, audit_copy)
    python_report = outer / "python-outcome.json"
    run(logs, "python-audit-tests", [sys.executable, "-B", "scripts/architecture_drift.py",
                                    "--python-suite-report", str(python_report)], env, audit_copy)
    python_passed = verify_python_tests(read_json(python_report), tests["python"])
    exe = cargo_target / "debug" / "examples" / (
        "structural_membership.exe" if args.target == TARGETS[0] else "structural_membership")
    for i, opts in enumerate(STRUCTURAL):
        run(logs, f"structural-membership-{i}", [str(exe), ".", *opts], env, audit_copy)
    run(logs, "typed-world-cfg-macro-matrix",
        [sys.executable, "-B", f"{AUDIT}/check_world.py", "--target", args.target, "--out", str(out),
         "--target-dir", str(cargo_target), "-j", str(args.jobs)], env, audit_copy)
    evidence = matrix_receipt(out, args.target)
    validate_materialized(audit_copy, after, entries)
    require(checkout(os.environ["GITHUB_SHA"]) == (head, tree), "original checkout changed")
    run_id, attempt = (os.environ["GITHUB_RUN_ID"], os.environ["GITHUB_RUN_ATTEMPT"])
    require(run_id.isdecimal() and attempt.isdecimal(), "invalid runner identity")
    evidence.update(status="drift-only", host=cfg, commit=head, tree=tree,
                    manifest_sha256=manifest_digest, manifest_paths=len(before),
                    canonical_sha256=snapshot_digest(before), audit_sha256=snapshot_digest(after),
                    raw_pins=len(PINS), changed_eol_paths=sum(before[f] != after[f] for f in PINS),
                    run_id=int(run_id), attempt=int(attempt), tests={"rust": rust_passed, "python": python_passed},
                    python=".".join(map(str, sys.version_info[:3])), structural_modes=len(STRUCTURAL))
    (outer / "receipt.json").write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("::notice::Architecture drift checks passed. Semantic acceptance is still open.")
    return evidence


if __name__ == "__main__":
    try:
        main()
    except DriftError as e:
        print(f"::error::{e}", file=sys.stderr)
        sys.exit(1)
    except (OSError, KeyError, ValueError, TypeError, AttributeError, IndexError, subprocess.SubprocessError):
        # Keep absolute checkout paths and unreviewed raw logs off hosted output.
        print("::error::Architecture evidence is missing, malformed or unreadable", file=sys.stderr)
        sys.exit(1)
