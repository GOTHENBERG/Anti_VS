"""Observed PR only. No deployment, reviewer or separate-approval claim."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import architecture_drift as a

REPO = "GOTHENBERG/Anti_VS"
REPO_ID, PR = 1459265082, 2
BASE = "de998d2602c07d0991b69a29195ea95c7b184d2d"
PREVIOUS = "78519c46232e76387e4b7fb2cadef2a6dc5c0a53"
ANCHOR = "b4ac34f15b972ba1e775fbcbe55b6730ef359e0f"
ANCHOR_TREE = "aec19db07c0703b4eeb4a13488649f480140986e"
FIX1 = "11f49a054ddcf2bdb6c7c4fb0cb831e17346b7db"
FIX1_TREE = "39b0fd548381e10ee05e69f870c0bf558c946dd9"
FIX2 = "18f5569d4e95f8d39272cb76adb63e3d114f9897"
FIX2_TREE = "4b79efd33562a0f794b3a0e4f892211654611fff"
TEST_FIX = "tools/architecture/audit/test_world_phase_now.py"
TEST_OLD_SHA = "686482ea0215341d116c968a27b7fad6e935e182f7f83f5aeaa9be008b410258"
TEST_NEW_SHA = "8c082392b8f28b6052764f3d71bb9ba378cee21a8531f298f815fbe155ff8a41"
LEGACY_MANIFEST = "f80d6b22f4ac86ae2b6500d7f992c28eeadd0fa91381befaa83c2211ab48fcb6"
BRANCH = "audit/s01-3-drift-gate"
REF = f"refs/pull/{PR}/merge"
WF = ".github/workflows/s013-pr-observed.yml"
HELPER = "scripts/s013_pr_observed.py"
WRAPPER = "scripts/architecture_drift.py"
CHANGE = {WF, HELPER, WRAPPER, a.INPUTS}
FOLLOWUP = {WF, HELPER, a.INPUTS}
CORRECTION_CHANGE = CHANGE | {TEST_FIX}
CORRECTION_FOLLOWUP = FOLLOWUP | {TEST_FIX}
stage = "initialization"
REGISTERS = ("world-types.tsv", "world-functions.tsv", "world-structural.tsv")
RUNNERS = dict(zip(a.TARGETS, ("windows-2022", "ubuntu-24.04")))
need = a.require

def encoded(x):
    return json.dumps(x, sort_keys=True, separators=(",", ":"), allow_nan=False).encode("ascii")

def dec(s):
    return isinstance(s,str) and re.fullmatch(r"[1-9][0-9]{0,19}",s) is not None

def event_identity(e, ev):
    global stage
    stage = "event-repository"
    p = ev["pull_request"]
    need(e["GITHUB_SERVER_URL"] == "https://github.com" and e["GITHUB_REPOSITORY"] == REPO
         and e["GITHUB_REPOSITORY_ID"] == str(REPO_ID) and e["GITHUB_EVENT_NAME"] == "pull_request"
         and ev["action"] in ("opened","reopened","synchronize"), "wrong GitHub PR event")
    need(all(v["id"] == REPO_ID and v["full_name"] == REPO for v in
             (ev["repository"],p["base"]["repo"],p["head"]["repo"])), "not a same-repository candidate")
    stage = "event-pr"
    need(p["state"] == "open" and ev["number"] == p["number"] == PR and p["base"]["ref"] == "master"
         and p["head"]["ref"] == BRANCH and p["base"]["sha"] == BASE, "unknown PR/branch/base: HOLD")
    stage = "event-payload-merge"
    # The webhook's test-merge field may describe an earlier calculation. The
    # run/ref/workflow SHA is authoritative and must be bound to exact Git parents/tree.
    payload_merge = p.get("merge_commit_sha")
    need(payload_merge is None or type(payload_merge) is str and a.OBJ.fullmatch(payload_merge),
         "malformed informational merge metadata")
    stage = "event-merge-sha"
    merge=e["GITHUB_SHA"]
    need(a.OBJ.fullmatch(merge) and merge!=BASE,"invalid actual merge SHA")
    stage = "event-head-sha"
    head=p["head"]["sha"]
    need(a.OBJ.fullmatch(head) and len({BASE,merge,head})==3,"invalid event head SHA")
    stage = "event-run-ref"
    need(e["GITHUB_REF"] == REF,"wrong run ref")
    stage = "event-workflow-ref"
    need(e["GITHUB_WORKFLOW_REF"] == f"{REPO}/{WF}@{REF}", "wrong workflow ref")
    stage = "event-workflow-sha"
    need(e["GITHUB_WORKFLOW_SHA"] == merge, "wrong workflow SHA")
    stage = "event-run"
    need(all(dec(e[k]) for k in ("GITHUB_RUN_ID","GITHUB_RUN_ATTEMPT")), "invalid run identity")
    return dict(repository=REPO, repository_id=REPO_ID, pr=PR, base=BASE, head=head, merge=merge,
                ref=REF, workflow_ref=e["GITHUB_WORKFLOW_REF"], workflow_sha=merge,
                run=int(e["GITHUB_RUN_ID"]), attempt=int(e["GITHUB_RUN_ATTEMPT"]))

def raw_git(path, rev):
    row = a.read_git("ls-tree","-z",rev,"--",path)
    m = re.fullmatch(rb"100644 blob ([0-9a-f]{40})\t"+re.escape(path.encode("ascii"))+rb"\x00",row)
    need(m is not None, "expected a plain control blob")
    oid = m[1].decode()
    size = int(a.read_git("cat-file","-s",oid))
    need(0 < size <= 1<<20,"control blob size")
    raw = a.read_git("cat-file","blob",oid)
    need(len(raw)==size and hashlib.sha1(b"blob "+str(size).encode()+b"\0"+raw).hexdigest()==oid,
         "raw control blob identity")
    return oid, raw

def headers(sha):
    lines = a.read_git("cat-file","commit",sha).split(b"\n\n",1)[0].splitlines()
    return ([x[5:].decode() for x in lines if x.startswith(b"tree ")],
            [x[7:].decode() for x in lines if x.startswith(b"parent ")])

def register_contract(rev):
    refs={t:{} for t in a.TARGETS}
    for k in REGISTERS:
        raw=raw_git("docs/architecture/"+k,rev)[1].replace(b"\r\n",b"\n")
        lines=raw.splitlines(keepends=True)
        for t in refs:
            selected=lines
            if k=="world-functions.tsv" and t==a.TARGETS[1]:
                selected=[line for line in lines if line.split(b"\t",4)[3:4]!=[b"msvc"]]
                need(len(lines)-len(selected)==1, "missing unique target-specific reference body")
            refs[t][k]={"rows":len(selected)-1,"sha256":a.sha(b"".join(selected))}
    return {t:a.sha(encoded(v)) for t,v in refs.items()}

def changed_paths(left, right):
    return set(a.read_git("diff-tree","--no-commit-id","--name-only","--no-renames","-r","-z",left,right).decode().split("\0")[:-1])


def provenance():
    global stage
    stage = "event-load"
    payload = a.read_json(Path(os.environ["GITHUB_EVENT_PATH"]))
    ctx = event_identity(os.environ, payload)
    merge, head = ctx["merge"], ctx["head"]
    stage = "checkout"
    _, tree = a.checked_checkout(merge)
    stage = "merge-head-parents"
    need(headers(merge)==([tree],[BASE,head]) and headers(head)==([tree],[FIX2]),
         "unexpected candidate parent, merge parents or non-identical candidate/merge trees")
    stage = "reviewed-ancestor"
    need(headers(ANCHOR)==([ANCHOR_TREE],[PREVIOUS]) and headers(FIX1)==([FIX1_TREE],[ANCHOR]) and headers(FIX2)==([FIX2_TREE],[FIX1]), "wrong reviewed ancestor chain")
    stage = "scope"
    need(changed_paths(PREVIOUS, ANCHOR)==CHANGE and changed_paths(ANCHOR,FIX1)==FOLLOWUP and changed_paths(FIX1,FIX2)==FOLLOWUP
         and changed_paths(FIX2,head)==CORRECTION_FOLLOWUP
         and changed_paths(PREVIOUS,head)==CORRECTION_CHANGE, "unknown candidate change scope: HOLD")
    stage = "control-blobs"
    controls = {path:raw_git(path,tree) for path in CORRECTION_CHANGE}
    # Independently reviewed, exactly one fixture-only normalization; no production guard or test ID changes.
    old_test=raw_git(TEST_FIX,FIX2)[1]
    new_test=controls[TEST_FIX][1]
    need(a.sha(old_test)==TEST_OLD_SHA and a.sha(new_test)==TEST_NEW_SHA
         and old_test.count(b"root = Path(temp)\n")==1
         and old_test.replace(b"root = Path(temp)\n", b"root = Path(temp).resolve()\n")==new_test,
         "unexpected fixture correction")
    ctx.update(tree=tree, workflow_oid=controls[WF][0], workflow_sha256=a.sha(controls[WF][1]),
               manifest_oid=controls[a.INPUTS][0], manifest_sha256=a.sha(controls[a.INPUTS][1]))
    stage = "manifest-baseline"
    old = raw_git(a.INPUTS, PREVIOUS)[1]
    need(a.sha(old)==LEGACY_MANIFEST, "wrong previous manifest")
    prior_pre,prior_post,prior_tests = a.parse_manifest(old)
    stage = "manifest-candidate"
    before,after,tests = a.parse_manifest(controls[a.INPUTS][1])
    need(len(prior_tests["rust"])==8 and sum(map(len,prior_tests["rust"].values()))==32 and len(prior_tests["python"])==140 and len(prior_pre)==352 and set(before)==set(prior_pre)|{WF,HELPER} and tests==prior_tests
         and all(before[k]==prior_pre[k] and after[k]==prior_post[k] for k in set(prior_pre)-{WRAPPER,TEST_FIX})
         and prior_pre[TEST_FIX]==prior_post[TEST_FIX]==TEST_OLD_SHA
         and before[TEST_FIX]==after[TEST_FIX]==TEST_NEW_SHA
         and all(before[k]==after[k]==a.sha(controls[k][1]) for k in (WF,HELPER,WRAPPER,TEST_FIX)),
         "drift of frozen baseline or observed controls")
    stage = "manifest-scope"
    a.require_scope(before,a.tree_entries(tree))
    stage = "register-contract"
    ctx.update(register_contract=register_contract(tree),canonical=a.snapshot_digest(before), materialized=a.snapshot_digest(after), tests_sha256=a.sha(encoded(tests)))
    stage = "ready"
    return ctx

def clean_env(outer):
    # A narrow process environment, NOT a syscall, network, or filesystem sandbox.
    src=os.environ
    forbidden=("RUSTC","RUSTFLAGS","RUSTC_WRAPPER","RUSTC_WORKSPACE_WRAPPER","RUSTC_BOOTSTRAP","CARGO_ENCODED_RUSTFLAGS",
               "CARGO_BUILD_TARGET","CARGO_TARGET_DIR","LD_PRELOAD","LD_AUDIT","DYLD_INSERT_LIBRARIES")
    need(not any(k in src for k in forbidden),"unexpected inherited tool override")
    copy=("PATH","HOME","USERPROFILE","SYSTEMROOT","WINDIR","TEMP","TMP","TMPDIR","COMSPEC","PATHEXT","LOCALAPPDATA","APPDATA",
          "PROGRAMFILES","PROGRAMFILES(X86)","PROGRAMDATA","PROGRAMW6432","NUMBER_OF_PROCESSORS","PROCESSOR_ARCHITECTURE",
          "ALLUSERSPROFILE","HOMEDRIVE","HOMEPATH","INCLUDE","LIB","LIBPATH","VCINSTALLDIR","VCTOOLSINSTALLDIR",
          "WINDOWSSDKDIR","WINDOWSSDKVERSION","UNIVERSALCRTSDKDIR","UCRTVERSION",
          "LANG","LC_ALL","LIBRARY_PATH","LD_LIBRARY_PATH","RUSTUP_HOME","RUSTUP_TOOLCHAIN","CARGO")
    env = {k:src[k] for k in copy if k in src}
    home = outer/"cargo-home"
    home.mkdir(exist_ok=False)
    env.update(CARGO_HOME=str(home),GIT_CONFIG_NOSYSTEM="1",GIT_CONFIG_GLOBAL=os.devnull,GIT_TERMINAL_PROMPT="0")
    for path in (outer,*outer.parents):
        need(not any((path/".cargo"/f).exists() for f in ("config","config.toml")), "unexpected ancestor Cargo config")
    return env

def file_record(path):
    size=a.plain(path).st_size
    need(0<size<=a.MAX_FILE,"register size")
    raw=path.read_bytes()
    return {"rows":len(raw.splitlines())-1,"sha256":a.sha(raw)}

def validate(r,ctx,target):
    shape={"trust","identity","target","runner","image","isolation","compiler","tests","matrix","registers","summary_sha256","semantic_complete"}
    need(type(r) is dict and set(r)==shape and r["trust"]=="pr-observed/v1" and type(r["identity"]) is dict
         and encoded(r["identity"])==encoded(ctx) and r["target"]==target and r["runner"]==RUNNERS[target]
         and re.fullmatch(r"[0-9][0-9.]{1,40}",r["image"]) and r["isolation"]=="cargo-offline;os-egress-not-enforced"
         and r["semantic_complete"] is False and a.HEX.fullmatch(r["summary_sha256"]), "receipt identity/schema")
    need(r["compiler"]=={"host":target,"release":a.TOOLCHAIN,"commit":a.RUST_COMMIT}
         and encoded(r["tests"])==encoded({"python":140,"rust":32,"suites":8,"structural_modes":5}), "native tests or compiler")
    m=r["matrix"]
    exact=dict(profiles=64,dep_info=704,cfg=416,rejected_profiles=32,qa_diagnostics=64)
    need(type(m) is dict and set(m)==set(exact)|{"world_sites"} and all(type(m[k]) is int and m[k]==v for k,v in exact.items())
         and type(m["world_sites"]) is int and 0<m["world_sites"]<10000000, "native matrix")
    reg=r["registers"]
    need(a.sha(encoded(reg))==ctx["register_contract"][target],"register bytes or counts differ from target-specific reviewed registers")
    need(type(reg) is dict and set(reg)==set(REGISTERS) and all(type(x) is dict and set(x)=={"rows","sha256"}
         and type(x["rows"]) is int and 0<x["rows"]<1000000 and a.HEX.fullmatch(x["sha256"]) for x in reg.values()),"register evidence")

def python_failure_kind(exc, root):
    # The backend raises trusted fixed strings. Never emit the exception text.
    if isinstance(exc,a.DriftError):
        reason=str(exc)
        if re.fullmatch(r"python-audit-tests failed \(exit -?[0-9]+\); raw logs not uploaded",reason):
            return "python-suite-exit"
        if reason in ("missing or malformed Python unittest result",
                      "Python unittest reported failed, skipped, expected-failure or unexpected-success tests",
                      "Python unittest IDs differ from reviewed inventory"):
            return "python-suite-inventory"
    # If the wrapper failed after entering the Python group but before even
    # attempting the next group, this is a last-group diagnostic, not a cause.
    try:
        logs=root/"logs"
        a.pure_dir(logs)
        if (logs/"python-audit-tests.txt").exists():
            a.plain(logs/"python-audit-tests.txt")
            if not any((logs/name).exists() for name in
                       ("structural-membership-0.txt","typed-world-cfg-macro-matrix.txt")):
                return "python-suite-unclassified"
    except (a.DriftError,OSError,ValueError):
        pass
    return None


def python_diagnostic(root, expected):
    """Diagnostic only, never an acceptance substitute; no private IDs/contents."""
    prefix="S013-PYTHON-DIAG "
    path=root/"python-outcome.json"
    try:
        a.pure_dir(root)
        if not path.exists():
            return prefix+"outcome-not-produced"
        size=a.plain(path).st_size
        need(0<size<=65536,"diagnostic ledger size")
        with path.open("rb") as f: raw=f.read(65537)
        need(len(raw)==size,"diagnostic ledger changed")
        o=json.loads(raw,object_pairs_hook=a.unique_object)
        need(type(o) is dict and set(o)==a.PY_RESULT_KEYS and type(o["successful"]) is bool,"diagnostic ledger schema")
        fields=("tests_run","errors","failures","skips","loader_errors","expected_failures","unexpected_successes")
        need(all(type(o[k]) is int and 0<=o[k]<=768 for k in fields),"diagnostic ledger counts")
        need(all(type(o[k]) is list and len(o[k])<=768 and all(type(v) is str and len(v)<=512 for v in o[k])
                 for k in ("discovered","passed")),"diagnostic ledger IDs")
        need(type(expected) is list and len(expected)==140 and a.unique_ids(expected,a.PY_CASE),"diagnostic expected IDs")
        ordered=sorted(expected)
        fixed=set(ordered)
        discovered=o["discovered"]
        passed=o["passed"]
        missing="".join("1" if x not in passed else "0" for x in ordered)
        numbers=[int(o["successful"]),len(discovered),o["tests_run"],len(passed),o["errors"],o["failures"],o["skips"],
                 o["loader_errors"],o["expected_failures"],o["unexpected_successes"],
                 len(set(discovered)-fixed),len(set(passed)-fixed)]
        keys=("success","discovered","run","passed","errors","failures","skips","loader_errors",
              "expected_failures","unexpected_successes","unknown_discovered","unknown_passed")
        return prefix+"ledger "+" ".join(f"{k}={n}" for k,n in zip(keys,numbers))+" missing_mask="+missing
    except (a.DriftError,OSError,ValueError,TypeError,KeyError):
        return prefix+"invalid-ledger"


def run_target(ctx,target):
    global stage
    stage = "native-runner"
    need(os.environ["RUNNER_OS"]==("Windows" if target==a.TARGETS[0] else "Linux")
         and os.environ["S013_RUNNER_ENVIRONMENT"]=="github-hosted","wrong runner")
    bindings=0
    def binding(s):
        global stage
        nonlocal bindings
        stage = "native-checkout"
        head,tree=a.checked_checkout(s)
        need((head,tree)==(ctx["merge"],ctx["tree"]),"observed checkout changed")
        bindings+=1
        stage = ("native-raw-inputs" if bindings==1 else
                 "native-materialization-compiler" if bindings==2 else "native-wrapper-finalize")
        return head,tree
    def manifest(raw):
        global stage
        stage = "native-manifest"
        need(a.sha(raw)==ctx["manifest_sha256"],"observed manifest changed")
        doc=a.parse_manifest(raw)
        stage = "native-raw-inputs"
        return doc
    def child_environment(outer):
        global stage
        stage = "native-environment"
        env=clean_env(outer)
        stage = "native-wrapper"
        return env
    stage = "native-raw-inputs"
    root=Path(os.environ["RUNNER_TEMP"])/"s013-architecture"
    try:
        ev=a.native(argparse.Namespace(target=target,jobs=1),binding,manifest,child_environment)
    except (a.DriftError,KeyError,ValueError,OSError,TypeError,AttributeError,IndexError,a.subprocess.SubprocessError) as exc:
        # The helper only observes evidence from its exact runner output directory.
        # Even a diagnostic failure cannot turn the backend failure into success.
        kind=python_failure_kind(exc,root)
        if kind is not None:
            stage=kind
            try:
                _, raw=raw_git(a.INPUTS,ctx["tree"])
                need(a.sha(raw)==ctx["manifest_sha256"],"diagnostic manifest")
                expected=a.parse_manifest(raw)[2]["python"]
                print(python_diagnostic(root,expected),file=sys.stderr,flush=True)
            except (a.DriftError,OSError,ValueError,TypeError,KeyError,a.subprocess.SubprocessError):
                print("S013-PYTHON-DIAG invalid-ledger",file=sys.stderr,flush=True)
        raise
    need(provenance()==ctx,"observed identity changed")
    stage = "native-receipt"
    r=dict(trust="pr-observed/v1",identity=ctx,target=target,runner=RUNNERS[target],image=os.environ["ImageVersion"],
           isolation="cargo-offline;os-egress-not-enforced",compiler=ev["host"],
           tests={**ev["tests"],"suites":8,"structural_modes":ev["structural_modes"]},
           matrix={k:ev[k] for k in ("profiles","dep_info","cfg","rejected_profiles","qa_diagnostics","world_sites")},
           registers={k:file_record(root/"audit"/k) for k in REGISTERS},summary_sha256=ev["reconciliation_sha256"],
           semantic_complete=ev["semantic_complete"])
    validate(r,ctx,target)
    raw=encoded(r)
    need(len(raw)<=8192,"large receipt")
    with (root/"observed.json").open("xb") as f: f.write(raw)
    with open(os.environ["GITHUB_OUTPUT"],"a",encoding="utf-8",newline="\n") as f:
        f.write("receipt="+raw.decode()+"\nsha256="+a.sha(raw)+"\n")

def aggregate(ctx, results):
    need(set(results)==set(a.TARGETS),"missing native job")
    digests={}
    for target,(result,raw,digest) in results.items():
        need(result=="success" and 0<len(raw)<=8192 and a.HEX.fullmatch(digest) and a.sha(raw)==digest,"missing/failed native receipt")
        r=json.loads(raw,object_pairs_hook=a.unique_object)
        need(encoded(r)==raw, "noncanonical native receipt")
        validate(r,ctx,target)
        digests[target]=digest
    return digests

def main():
    global stage
    cmd=sys.argv[1:]
    if cmd==["aggregate"]:
        stage = "aggregate-results"
        need(all(os.environ.get(k+"_RESULT")=="success" for k in ("MSVC","GNU")), "HOLD: both native jobs must succeed")
    ctx=provenance()
    if cmd==["check"]:
        payload = a.read_json(Path(os.environ["GITHUB_EVENT_PATH"]))
        # Report a bounded enum only, after authoritative Git binding succeeded.
        if payload["pull_request"].get("merge_commit_sha") not in (None, ctx["merge"]):
            print("PR-observed preflight PASS: informational webhook merge differs; exact run Git graph matched.")
        else:
            print("PR-observed preflight PASS: exact run Git graph matched.")
        return
    if cmd==["native"]: return run_target(ctx,os.environ["AUDIT_TARGET"])
    need(cmd==["aggregate"],"bad command")
    stage = "aggregate-receipt"
    result=aggregate(ctx,{t:(os.environ[k+"_RESULT"],os.environ[k+"_RECEIPT"].encode("ascii"),os.environ[k+"_SHA"])
                          for t,k in zip(a.TARGETS,("MSVC","GNU"))})
    for t,h in result.items(): print(t,h)
    print("Two native PR-observed receipts matched. Not semantic acceptance or deployment approval.")

if __name__=="__main__":
    try: main()
    except (a.DriftError,KeyError,ValueError,OSError,TypeError,AttributeError,IndexError,a.subprocess.SubprocessError):
        # stage is assigned only from literals in this file. Never print event
        # fields, exception values, filesystem paths, environment or credentials.
        print("HOLD: PR-observed preflight/evidence stage="+stage,file=sys.stderr)
        sys.exit(1)
