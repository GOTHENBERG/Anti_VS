"""S01.3: compare the syn type frontier with the reviewed S01.1 address index.

A source coordinate is not a Rust DefId. Module-local carrier/alias propagation
is conservative; foreign names and inferred locals are NOT ownership proofs.
The V17 index preserves reviewed *addresses*, not new compiler results. Macro
root types are checked by the compiler/schema lane. Leaf counts are logical.
"""
from collections import Counter, defaultdict
from hashlib import sha256
import json
import tomllib

from collect_world import ROOT, require

DOCS = ROOT / 'docs/architecture'
WORLD = 'src/ecs/world.rs'
MOBS = 'src/ecs/mobs.rs'
CLIENT = 'src/network/client_projection.rs'
DTO = 'src/network/snapshot_v1.rs'
COLLECTIONS = frozenset('Vec VecDeque HashSet HashMap BTreeMap BTreeSet BinaryHeap '
                        'SmallVec IndexSet IndexMap LinkedList'.split())
TABLES = {
    'bosses': ('BossTable', 'kernel.boss.roster'),
    'directors': ('DirectorTable', 'kernel.director'),
    'mobs': ('MobTable', 'kernel.mobs'),
    'projectiles': ('ProjectileTable', 'kernel.projectiles'),
    'gems': ('GemTable', 'kernel.gems'),
    'structures': ('StructureTable', 'kernel.structures'),
    'acid_pools': ('AcidPoolTable', 'kernel.pools-and-holes'),
    'black_holes': ('BlackHoleTable', 'kernel.pools-and-holes'),
}
GUEST = 'net.guest.projected_world'
V1 = 'net.v1.entities'
HEADER = ('file', 'location', 'kind', 'lexical_owner', 'member', 'syntax',
          'class', 'via', 'dataset_or_candidate_anchors', 'v17', 'guards')


def digest(obj):
    raw = json.dumps(obj, sort_keys=True, ensure_ascii=False, separators=(',', ':'))
    return sha256(raw.encode()).hexdigest()


def loc(row):
    return f"{row['line']}:{row['column']}"


def index(rows, name):
    result = {r[name]: r for r in rows}
    require(len(result) == len(rows), f'duplicate {name}')
    return result


def compact(value):
    return ''.join(value.split())


TRANSITION_FILE = "world-types-transition.json"
TRANSITION_DIGEST = "f98fa5bc01bb1043afd821a5d17e6f7cb1b4c6b57d9735e2f4e8f7525f975296"
GAIT = "src/render/sprites/paladin/gait.rs"
MOTION = "src/network/client_projection/local_motion.rs"


def row_shape(row):
    return {k: v for k, v in row.items() if k not in ("line", "column", "begin")}


def transitioned_file(path, proof, spec, record, by_loc):
    # Reproduce the *old* immutable per-module V17 address witness, then check the
    # independent current file/imports/ordered mapped Syn witness. No fuzzy lookup.
    old_keys = proof["addresses"].split()
    require(proof["scope"] == "same-input" and record["sha256_lf"] == spec["current_lf"]
            and digest(record["imports"]) == spec["current_imports_sha256"], "transition file/import drift")
    old, current, scopes = {}, {}, {}
    for old_at, now_at, old_begin in spec["mapped"]:
        require(now_at in by_loc and old_at not in old and now_at not in scopes, "ambiguous type transition")
        live = by_loc[now_at]
        shape = row_shape(live)
        require(sum(row_shape(q) == shape for q in record["rows"]) == 1, "ambiguous current syntax")
        before = dict(live)
        before["line"], before["column"] = map(int, old_at.split(":"))
        before.pop("begin", None)
        if old_begin is not None:
            require(type(old_begin) is int and 0 < old_begin <= before["line"], "invalid old begin")
            before["begin"] = old_begin
        label = "transition:syntax-only"
        if (path, old_at, now_at) == (GAIT, "73:9", "85:9"):
            require((live["kind"], live["owner"], live["name"], live["hint"]) ==
                    ("local", "WalkCycles::present_with_pose", "active", "array-init"), "wrong gait move")
            before["owner"] = "WalkCycles::present"
            require(not any(row_shape(q) == row_shape(before) for q in record["rows"]), "old gait still present")
            label = "transition:explicit-owner-move"
        old[old_at], current[old_at], scopes[now_at] = before, live, label
    for retired in spec["retired"]:
        old_at = loc(retired)
        require(old_at not in old and retired["kind"] == "local" and
                not any((q["owner"], q["name"]) == (retired["owner"], retired["name"])
                        for q in record["rows"]), "retired local still present or duplicated")
        old[old_at] = retired
    require(set(old) == set(old_keys) and len(old) == len(old_keys), "incomplete historical type partition")
    require(digest([path, spec["old_lf"], spec["old_imports"], [old[k] for k in old_keys]]) ==
            proof["witness"], "historical transition witness drift")
    require(digest([path, spec["current_lf"], record["imports"], [current[k] for k in old_keys if k in current]]) ==
            spec["current_mapped_witness"], "current transition witness drift")
    return {(path, key): label for key, label in scopes.items()}


def check_transition_sources(root, transition):
    source = (root / GAIT).read_text(encoding="utf-8").splitlines()
    require(source[73].strip() ==
            "self.present_with_pose(actors, LocalDrawPose::default(), alpha, dt, running);" and
            source[76].strip() == "pub(crate) fn present_with_pose(" and
            source[84].strip() == "let mut active = [false; MAX_BOSSES + 1];", "gait delegate drift")
    guest = transition["guest"]
    require(guest["module"] == MOTION and guest["scope"] ==
            "guest-local presentation prediction only; no wire or Authority claim", "guest transition scope")
    for path, lf in [(CLIENT, guest["guest_lf"]), (MOTION, guest["module_lf"])]:
        require(sha256((root / path).read_bytes().replace(b"\r\n", b"\n")).hexdigest() == lf,
                "guest type sources drift")
    src = (root / CLIENT).read_text(encoding="utf-8").splitlines()
    motion = (root / MOTION).read_text(encoding="utf-8").splitlines()
    require(src[19].strip() == "mod local_motion;" and src[42].strip() == "local_motion: local_motion::LocalMotion,"
            and "self.local_motion.observe(" in src[222] and "fn local_draw_pose(" in src[302]
            and "LocalDrawPose(self.local_motion.present(" in src[303] and
            motion[22].strip() == "pub(super) struct LocalMotion(Option<Sample>);", "guest-local draw path drift")


def checked_rows(facts, graph, rules, root, transition=None):
    require(facts['schema'] == 'anti-vs/syn-types/1', 'unexpected type inventory version')
    files = facts['files']
    covered = graph['covered_files']
    effective = {p for c in graph['cases'] if not c['rejected'] for p in c['files']}
    require(files and len(files) == len(covered) and set(files) == set(covered) == effective,
            'type inputs disagree with the supported cfg file union')
    require(set(rules['source']) <= set(files), 'missing historical module')
    modules = {}
    if transition is not None:
        require(digest(transition) == TRANSITION_DIGEST and
                transition["schema"] == "anti-vs/repeated-type-transition/1" and
                transition["historical_syn_sha256"] == "de72187131c1d306dfbe29a58d68124980ba5d6f230adec68b70cdad1cf89595"
                and digest(facts) == transition["current_syn_sha256"] and
                digest(rules) == transition["v17_rules_digest"] and
                rules["source_identity"] == transition["v17_source_identity"], "unreviewed type transition")
        modules = transition["modules"]
        require(len(files) == 183 and len(rules["source"]) == 145 and
                len(modules) == 14 and set(modules) <= rules["source"].keys(), "wrong type transition domain")
    reviewed = {}
    for path, record in files.items():
        source = (root / path).resolve()
        require(path.startswith(('src/', 'sim/')) and path.endswith('.rs')
                and '\\' not in path and ':' not in path and '..' not in path.split('/')
                and source.is_relative_to(root.resolve()), 'invalid type input')
        actual = sha256(source.read_bytes().replace(b'\r\n', b'\n')).hexdigest()
        require(actual == record['sha256_lf'], f'stale syn facts: {path}')
        by_loc = {loc(r): r for r in record['rows']}
        require(len(by_loc) == len(record['rows']), f'duplicate declaration: {path}')
        if path not in rules['source']:
            continue
        proof = rules['source'][path]
        if path in modules:
            reviewed.update(transitioned_file(path, proof, modules[path], record, by_loc))
            continue
        keys = proof['addresses'].split()
        require(len(set(keys)) == len(keys) and set(keys) <= by_loc.keys(),
                f'missing/duplicate S01.1 type addresses: {path}')
        require(proof['scope'] in ('same-input', 'shape-only'), 'unknown archive scope')
        require(digest([path, actual, record['imports'], [by_loc[k] for k in keys]]) == proof['witness'],
                f'review type or source change: {path}')
        reviewed.update({(path, key): proof['scope'] for key in keys})
    if transition is None:
        require(len(reviewed) == rules['address_count'] == 2717, 'historical type address mismatch')
    else:
        require(Counter(reviewed.values()) == {"same-input": 2415, "shape-only": 18,
                "transition:syntax-only": 271, "transition:explicit-owner-move": 1} and
                len(reviewed) + sum(len(m["retired"]) for m in modules.values()) ==
                rules["address_count"] == 2717, "wrong historical/current type counts")
        check_transition_sources(root, transition)
    return reviewed


def schema_leaves(data, rules, shapes):
    storage = index(data['physical_storage'], 'storage_type')
    physical = {pair[0] for pair in TABLES.values()}
    require(set(storage) == physical | {'VisibleMobs'} == set(rules['leaves']),
            'unexpected set of physical tables')
    require(set(shapes) == (physical - {'MobTable'}) | {'VisibleMobs', 'SimulationColumns'},
            'unexpected generated table')
    all_shapes = {**shapes, 'MobTable': shapes['VisibleMobs'] + shapes['SimulationColumns']}
    rows = []
    for name, table in sorted(storage.items()):
        fields = all_shapes[name]
        names = {key for key, _ in fields}
        require(len(names) == len(fields) == table['physical_columns']
                and [compact(f'{k}:{v}') for k, v in fields] ==
                    [compact(s) for s in table['column_root_types']], f'wrong schema: {name}')
        leaves = rules['leaves'][name]
        require(len(leaves) == len({s for s, _ in leaves}) == table['logical_leaf_paths']
                and {s.partition('.')[0].partition('[')[0] for s, _ in leaves} == names,
                f'logical leaf coverage: {name}')
        for member, shape in leaves:
            rows.append(('-', '-', 'schema-leaf', name, member, shape, 'logical-not-ABI',
                         'schema-root', table['current_family'], 'logical', '-'))
    require(len(rows) == 287, 'historical generated leaf mismatch')
    return storage, rows


def check_guest_hints(hints, transition, guest_rows):
    guest = transition["guest"]
    require(set(guest_rows) == {h["path"].split(".",1)[1] for h in hints} and
            all(len(v) == 1 for v in guest_rows.values()), "ambiguous guest field declaration")
    require(digest(hints) == guest["current23_hint_digest"] and len(hints) == 23
            and all(h.get("atomic_claim") is False for h in hints), "guest value layout drift")
    old = []
    for h in hints:
        if h["path"] == "ClientProjection.local_motion":
            continue
        # Source-address translation goes through the reviewed explicit old/new
        # field map, never through guessed line offsets or a same-name fallback.
        field = h["path"].split(".", 1)[1]
        row, = guest_rows[field]
        address = loc(row)
        mapped = [old_at for old_at, now_at, _ in transition["modules"][CLIENT]["mapped"] if now_at == address]
        require(len(mapped) == 1 and row["line"] == h["at"], "unmapped projected field")
        old.append({**h, "at": int(mapped[0].split(":")[0])})
    require(len(old) == 22 and digest(old) == guest["historical22_hint_digest"], "old projected layout drift")
    local, = guest_rows["local_motion"]
    require(local == guest["current_local_declaration"] and loc(local) == "43:5" and
            local["type"] == "local_motion :: LocalMotion" and
            guest["current_local_hint"] in hints, "unapproved local render field")


def known_bindings(files, datasets, storage, transition=None):
    """Return explicit role contracts. A file:line coincidence alone is never one."""
    fields = {}
    for path in (WORLD, CLIENT, MOBS, DTO, 'src/ecs/systems/combat.rs'):
        for r in files[path]['rows']:
            if r['kind'] == 'field':
                fields.setdefault((path, r['owner'], r['name']), []).append(r)
    bindings = {}

    def bind(path, owner, member, spelling, role, dataset, anchor=None):
        rows = fields.get((path, owner, member), [])
        require(len(rows) == 1, f'missing or ambiguous {path}::{owner}.{member}')
        row = rows[0]
        require(compact(row['type']) == compact(spelling) and dataset in datasets,
                f'wrong type or dataset: {path}::{owner}.{member}')
        require(not anchor or anchor == f"{path}:{row['line']}", f'stale owner: {anchor}')
        bindings[path, loc(row)] = role, dataset

    def imports(path):
        return {compact(tree) for scope, tree, guards in files[path]['imports'] if not scope and not guards}

    require(['', 'super :: bosses :: BossTable as BossRoster', []] in files[WORLD]['imports']
            and 'super::mobs::{MobTable,VisibleMobs}' in imports(WORLD)
            and 'crate::ecs::mobs::VisibleMobs' in imports(CLIENT), 'check table imports')
    require(any(s.startswith('crate::ecs::world::{') and 'BossRoster' in s.split('{')[1].rstrip('}').split(',')
                for s in imports(CLIENT)), 'check projected roster import')
    for member, (table, family) in TABLES.items():
        guest = 'VisibleMobs' if member == 'mobs' else table
        require(storage[table]['current_family'] == family, f'wrong family: {table}')
        own_ty = {'mobs': 'MobTable', 'bosses': 'BossRoster'}.get(member, f'super::{member}::{table}')
        guest_ty = {'mobs': 'VisibleMobs', 'bosses': 'BossRoster'}.get(member, f'crate::ecs::{member}::{table}')
        view_ty = 'VisibleMobs' if member == 'mobs' else own_ty
        bind(WORLD, 'World', member, own_ty, 'authority', family, storage[table]['owner_authority'])
        bind(CLIENT, 'ClientProjection', member, guest_ty, 'projection', GUEST, storage[guest]['owner_guest'])
        bind(WORLD, 'MatchView', member, f"&'a {view_ty}", 'borrowed', 'kernel.world.scope')
    require(storage['VisibleMobs']['current_family'] == GUEST
            and not storage['VisibleMobs'].get('owner_authority')
            and not storage['MobTable'].get('owner_guest'), 'mob authority/projection boundary')
    bind(MOBS, 'MobTable', 'visible', 'VisibleMobs', 'owned-subset', 'kernel.mobs')
    bind(MOBS, 'MobTable', 'simulation', 'SimulationColumns', 'owned-subset', 'kernel.mobs')
    for dataset, path, owner in [(V1, DTO, 'World'), (GUEST, CLIENT, 'ClientProjection')]:
        hints = [h for h in datasets[dataset]['typed_member_hints']
                 if h['source_path'] == path and h['path'].startswith(owner + '.')]
        require(len(hints) == len({h['path'] for h in hints})
                and {h['path'] for h in hints} == {f'{o}.{m}' for p, o, m in fields if p == path and o == owner},
                f'incomplete value layout: {path}')
        if path == CLIENT and transition is not None:
            check_guest_hints(hints, transition, {m: v for (p, o, m), v in fields.items()
                                                 if (p, o) == (path, owner)})
        for hint in hints:
            if path == CLIENT and transition is not None and hint == transition["guest"]["current_local_hint"]:
                continue    # Deliberately not a Guest dataset access/ownership binding.
            bind(path, owner, hint['path'].split('.')[1], hint['type_observed'],
                 'external-value' if dataset == V1 else 'projection', dataset, f"{path}:{hint['at']}")
    scratch = [row for row in datasets.values() if row.get('source_symbol', '').startswith('CombatScratch.')]
    require(len(scratch) == len({r['source_symbol'] for r in scratch}) == 21, 'scratch identity drift')
    for row in scratch:
        anchor = row['declaration'][0]
        member = row['source_symbol'].partition('.')[2]
        require(row['id'] == f'sim.combat.scratch.{member}' and row['classification'] in {
                    'derived_ephemeral', 'presentation_staging', 'combat_work', 'fixed_scalar_temp'}
                and anchor['path'] == 'src/ecs/systems/combat.rs', f'scratch role: {member}')
        bind(anchor['path'], 'CombatScratch', member, row['rust_container'], 'scratch:' + row['classification'], row['id'],
             f"{anchor['path']}:{anchor['line']}")
    table_names = set(storage) | {'BossRoster', 'SimulationColumns'}
    for (path, owner, member), candidates in fields.items():
        if (path, owner) not in {(WORLD, 'World'), (WORLD, 'MatchView'),
                                 (CLIENT, 'ClientProjection'), (DTO, 'World')}:
            continue
        for row in candidates:
            names = {p.rpartition('::')[2] for p in row['paths']}
            require('SimulationColumns' not in names, f'simulation columns outside MobTable: {path}.{member}')
            if table_names & names:
                require(path != DTO and (path, loc(row)) in bindings and member in TABLES,
                        f'unregistered table occurrence: {path}::{owner}.{member}')
    return bindings


def direct(row):
    names = {p.rpartition('::')[2] for p in row['paths']}
    if names & COLLECTIONS or set(row['markers']) & {'array', 'slice', 'type-macro'}:
        return 'explicit'
    if row['hint']:
        return 'candidate:' + row['hint']
    return ''


def carrier(row):
    if row['kind'] == 'alias':
        return '::'.join(filter(None, (row['owner'], row['name'])))
    if row['kind'] == 'payload':
        return row['owner'].rpartition('::')[0]
    if row['kind'] in ('field', 'union'):
        return row['owner']
    return ''


def frontier(files, bindings):
    """Compute a finite syntactic fixed point, not a guessed cross-module type identity."""
    reasons = {}
    shapes = set()
    nicknames = {value[0] for value in TABLES.values()} | {'VisibleMobs', 'BossRoster'}
    for path, info in files.items():
        for row in info['rows']:
            key = path, loc(row)
            why = direct(row)
            if key in bindings:
                why = 'contract'
            if why:
                reasons[key] = why
                if owner := carrier(row):
                    shapes.add((path, owner))
    while True:
        before = len(shapes)
        for path, info in files.items():
            for row in info['rows']:
                key = path, loc(row)
                if key in reasons:
                    continue
                scope = row['owner'].split('::')
                refs = {prefix for name in row['paths'] if '::' not in name
                        for i in range(len(scope) + 1)
                        if (path, prefix := '::'.join([*scope[:i], name])) in shapes}
                if refs:
                    reasons[key] = 'local:' + ','.join(sorted(refs))
                    if owner := carrier(row):
                        shapes.add((path, owner))
        if len(shapes) == before:
            break
    # Keep same-spelling candidates visible, never merge them as a single type.
    nicknames.update(n.rpartition('::')[2] for _, n in shapes)
    for path, info in files.items():
        for row in info['rows']:
            key = path, loc(row)
            if key in reasons:
                continue
            if row['kind'] in ('alias', 'associated', 'item-macro'):
                reasons[key] = row['kind']
            elif any(p.rpartition('::')[2] in nicknames for p in row['paths']):
                reasons[key] = 'name-review'
    return reasons


def render(data, graph, facts, rules, shapes, root=ROOT, transition=None):
    require(rules['schema'] == 'anti-vs/repeated-type-index/1' and
            rules['source_identity'] == data['source_identity'], 'wrong address baseline')
    datasets = index(data['datasets'], 'id')
    require(len(datasets) == data['dataset_count'], 'dataset count drift')
    reviewed = checked_rows(facts, graph, rules, root, transition)
    files = facts['files']
    storage, logical = schema_leaves(data, rules, shapes)
    bindings = known_bindings(files, datasets, storage, transition)
    reasons = frontier(files, bindings)
    # This new field is visible for schema completeness, not as a contract, V17
    # address, wire row or parallel/world permission. Do not propagate it in frontier().
    local_draw = (CLIENT, "43:5") if transition is not None else None
    if local_draw:
        require(local_draw not in bindings and local_draw not in reviewed, "local draw acquired a contract")
        reasons[local_draw] = "new-local-field"
    anchors = defaultdict(set)
    hints = defaultdict(set)
    for row in datasets.values():
        for ref in row.get('typed_member_hints', ()):
            shape = ref.get('type_observed') or ref.get('type') or ref.get('rust_type')
            if shape:
                hints[ref['source_path'], ref.get('at', ref.get('line')), ref['path'],
                      compact(shape)].add(row['id'])
        for group in row['first_party_source_anchors']:
            for line in group['lines']:
                anchors[group['file'], line].add(row['id'])
    result = [HEADER]
    classes = Counter()
    origins = Counter()
    for path, info in sorted(files.items()):
        for row in sorted(info['rows'], key=lambda r: (r['line'], r['column'])):
            key = path, loc(row)
            if key not in reasons:
                continue
            why = reasons[key]
            site = path, row['line'], row['owner'] + '.' + row['name'], compact(row['type'])
            if key == local_draw:
                role, ids = "guest-local-render-only", "-"
            elif key in bindings:
                role, ids = bindings[key]
            elif hints[site]:
                role, ids = 'typed-hint', ','.join(sorted(hints[site]))
            else:
                role = 'anchor-only' if anchors[path, row['line']] else 'no-direct-anchor'
                ids = ','.join(sorted(anchors[path, row['line']])) or '-'
            classes[role] += 1
            origins[why.partition(':')[0]] += 1
            result.append((path, loc(row), row['kind'], row['owner'] or '-', row['name'],
                           row['type'] or '-', role, why, ids, reviewed.get(key, '-'),
                           ';'.join(row['guards']) or '-'))
    result.extend(logical)
    require(all(len(row) == len(HEADER) and not any(set(v) & set('\t\r\n') for v in row)
                for row in result), 'invalid type report row')
    text = ''.join('\t'.join(row) + '\n' for row in result)
    stats = dict(files=len(files), declarations=len(reasons),
                      historical_addresses=rules["address_count"], historical_shape_only=sum(
                          s == 'shape-only' for s in reviewed.values()), logical_leaves=len(logical),
                      direct_contracts=len(bindings), classes=dict(classes), origins=dict(origins))
    if transition is not None:
        stats.update(current_mapped_addresses=len(reviewed), retired_historical_locals=12,
                     current_syntax_transitions=271, explicit_owner_moves=1, new_local_render_fields=1)
    return text, stats


def verify_types(data, graph, out):
    """Fail closed on inventory drift; never rewrite the approved address set."""
    try:
        rules = tomllib.loads((DOCS / 'world-types.toml').read_text(encoding='utf-8'))
        shapes = json.loads((DOCS / 's01-3-macros.json').read_bytes())['shapes']
        facts = json.loads((out / 'types.json').read_bytes())
        transition_path = DOCS / TRANSITION_FILE
        require(not transition_path.is_symlink(), "invalid type transition path")
        transition = None
        # If absent, use the unchanged V17-only source/coordinate verification.
        # A present but incompatible sidecar or epoch must fail, never fall back.
        if transition_path.exists():
            transition = json.loads(transition_path.read_bytes())
            require(isinstance(transition, dict), "invalid type transition")
        text, stats = render(data, graph, facts, rules, shapes, transition=transition)
        expected = (DOCS / 'world-types.tsv').read_text(encoding='utf-8')
        path = out / 'world-types.tsv'
        require(not path.is_symlink() and (not path.exists() or not path.samefile(DOCS / path.name)),
                'expected type report cannot be an output')
        path.write_bytes(text.encode())
        require(text == expected, 'repeated type report drift; see world-types.tsv')
        return stats
    except (KeyError, OSError, TypeError, AttributeError, IndexError) as error:
        raise ValueError(f'invalid repeated type inputs: {error}') from error
