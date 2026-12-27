"""Focused tests of the type join. Real syn facts come from collect_world."""
import copy
import json
import tomllib
import unittest

import world_types as wt


def decl(kind, owner, member, at, paths, markers=()):
    return dict(kind=kind, owner=owner, name=member, line=at, column=1,
                paths=paths, markers=markers, hint='')


class TypeFrontier(unittest.TestCase):
    def test_alias_in_nested_payload_reaches_local_owner(self):
        rows = [
            decl('field', 'Root', 'nested', 1, ['Inner']),
            decl('payload', 'Inner::Active', '0', 2, ['Option', 'Track']),
            decl('field', 'Track', 'rows', 3, ['Rows']),
            decl('alias', '', 'Rows', 4, ['std::vec::Vec', 'Entry']),
            decl('field', 'Other', 'arg', 5, ['u8']),
        ]
        result = wt.frontier({'src/a.rs': {'rows': rows}}, {})
        self.assertEqual(result, {('src/a.rs', f'{i}:1'): value for i, value in enumerate(
            ('local:Inner', 'local:Track', 'local:Rows', 'explicit'), start=1)})

    def test_same_name_in_another_module_is_not_an_alias(self):
        a = decl('field', 'World', 'pool', 7, ['Vec', 'Entry'])
        b = decl('field', 'Snapshot', 'state', 7, ['World'])
        result = wt.frontier({'src/a.rs': {'rows': [a]}, 'src/b.rs': {'rows': [b]}}, {})
        self.assertEqual(result['src/a.rs', '7:1'], 'explicit')
        self.assertEqual(result['src/b.rs', '7:1'], 'name-review')

    def test_signature_does_not_allocate_a_collection(self):
        a = decl('alias', '', 'Callback', 1, [], ['signature'])
        b = decl('field', 'Effects', 'callback', 2, ['Callback'])
        self.assertEqual(wt.frontier({'src/a.rs': {'rows': [a, b]}}, {}),
                         {('src/a.rs', '1:1'): 'alias'})

    def test_ambiguous_materialization_is_a_candidate(self):
        local = decl('local', 'run', 'items', 7, [])
        local['hint'] = 'materialize'
        self.assertEqual(wt.direct(local), 'candidate:materialize')


class TypeSchema(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        def read(name):
            return tomllib.loads((wt.DOCS / name).read_text(encoding='utf-8'))
        cls.data = read('data.toml')
        cls.rules = read('world-types.toml')
        cls.shapes = json.loads((wt.DOCS / 's01-3-macros.json').read_bytes())['shapes']

    def test_visible_columns_are_a_subset_not_a_second_authority(self):
        storage, leaves = wt.schema_leaves(self.data, self.rules, self.shapes)
        self.assertEqual(len(leaves), 287)
        self.assertEqual(sum(len(fields) for fields in self.shapes.values()), 129)
        self.assertEqual(storage['VisibleMobs']['column_root_types'],
                         storage['MobTable']['column_root_types'][:12])

    def test_swapped_columns_with_same_width_are_rejected(self):
        changed = copy.deepcopy(self.shapes)
        fields = changed['SimulationColumns']
        fields[1], fields[2] = fields[2], fields[1]
        with self.assertRaisesRegex(ValueError, 'wrong schema: MobTable'):
            wt.schema_leaves(self.data, self.rules, changed)

    def test_leaf_cannot_move_to_another_table(self):
        changed = copy.deepcopy(self.rules)
        changed['leaves']['GemTable'][0][0] = 'boss_pos.x'
        with self.assertRaisesRegex(ValueError, 'logical leaf coverage: GemTable'):
            wt.schema_leaves(self.data, changed, self.shapes)


class TypeTransitionChecks(unittest.TestCase):
    def test_file_transition_keeps_two_independent_witnesses(self):
        path = 'src/scope.rs'
        one = decl('local', 'run', 'items', 5, ['Vec'])
        gone = decl('local', 'run', 'old_items', 8, ['Vec'])
        two = {**one, 'line': 15, 'begin': 14}
        old_imports, new_imports = [['', 'crate :: owned :: Item', []]], [['', 'crate :: view :: Item', []]]
        record = {'rows': [two], 'imports': new_imports, 'sha256_lf': 'B'}
        proof = {'scope': 'same-input', 'addresses': '5:1 8:1',
                 'witness': wt.digest([path, 'A', old_imports, [one, gone]])}
        spec = {'old_lf': 'A', 'current_lf': 'B', 'old_imports': old_imports,
                'current_imports_sha256': wt.digest(new_imports),
                'current_mapped_witness': wt.digest([path, 'B', new_imports, [two]]),
                'mapped': [['5:1', '15:1', None]], 'retired': [gone]}
        def apply(s=spec, r=record, p=proof):
            return wt.transitioned_file(path, p, s, r, {wt.loc(q): q for q in r['rows']})
        self.assertEqual(apply(), {(path,'15:1'): 'transition:syntax-only'})
        # With no transition, new syntax cannot enter via the legacy path.
        from pathlib import Path
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'src').mkdir()
            (root / path).write_bytes(b'changed')
            from hashlib import sha256
            lf = sha256(b'changed').hexdigest()
            changed = {**record, 'sha256_lf':lf, 'rows':[one,gone]}
            with self.assertRaisesRegex(ValueError, "review type or source change"):
                wt.checked_rows({'schema':'anti-vs/syn-types/1','files':{path:changed}},
                                {'covered_files':[path],'cases':[{'rejected':False,'files':[path]}]},
                                {'source':{path:proof},'address_count':2717}, root)
        for delta in ({'current_lf': 'A'}, {'old_lf': 'B'},
                      {'old_imports': new_imports}, {'current_imports_sha256': wt.digest(old_imports)},
                      {'retired': []}, {'mapped': spec['mapped'] * 2},
                      {'current_mapped_witness': proof['witness']}):
            with self.subTest(delta=delta), self.assertRaises(ValueError):
                apply(s=spec | delta)
        for rows in ([two, {**two,'line':17}], [two, gone], [{**two, 'owner':'other'}],
                     [{**two, 'guards':['cfg(test)']}], [{**two, 'begin':13}]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                apply(r=record | {'rows':rows})

    def test_guest_local_metadata_is_not_a_layout_wildcard(self):
        # Real sidecar + exact post-data layout; no type output or positive execution is synthesized.
        spec = json.loads((wt.DOCS / wt.TRANSITION_FILE).read_bytes())
        self.assertEqual(wt.digest(spec), wt.TRANSITION_DIGEST)
        data = tomllib.loads((wt.DOCS / 'data.toml').read_text(encoding='utf-8'))
        hints = next(q['typed_member_hints'] for q in data['datasets'] if q['id']==wt.GUEST)
        self.assertEqual(len(hints), 23)
        bad = [copy.deepcopy(hints), copy.deepcopy(hints), copy.deepcopy(hints), copy.deepcopy(hints)]
        bad[0].pop()
        bad[1].append({**hints[-1], 'path':'ClientProjection.another'})
        bad[2][0]['at'] += 1
        next(q for q in bad[3] if q['path']=='ClientProjection.local_motion')['atomic_claim'] = True
        for wrong in bad:
            fields = {q['path'].split('.',1)[1]:[{}] for q in wrong}
            with self.subTest(layout=len(wrong)), self.assertRaises(ValueError):
                wt.check_guest_hints(wrong, spec, fields)


if __name__ == '__main__':
    unittest.main()
