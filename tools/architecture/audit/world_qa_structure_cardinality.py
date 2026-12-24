"""Independent supplemental QA-local packed StructureTable cardinality reads."""
from collections import Counter
from collections.abc import Mapping
from dataclasses import dataclass
from hashlib import sha256
import csv
from io import StringIO
import re

from collect_world import APP, ROOT, require
import world_diagnostics as qa
import world_qa_cardinality as mob_scope

KIND = "qa_structure_cardinality"
NAME = "world-qa-structure-cardinality.tsv"
PHASE, DATASET, MASK = "P6.Tool1.qa_owner", "qa.local.lab", "tool.qa_owned_world"
NORMAL = "ff000000ff000000"
UPPER = frozenset(f"N{i:02}" for i in (*range(24, 32), *range(56, 64)))
BOTH = UPPER | {t.lower() for t in UPPER}
METHOD = re.compile(r"::(Mob|Structure)Table::(len|is_empty)$")
NORMAL_61_SHA256 = "0a2c8ac039f53f6c14d0e0d96f2b231fab84432846e73b8fd876d9d295d7f139"
DIAGNOSTICS_SHA256 = "7a8f401e95eeafee8c2c33318f657f25ef68377c0ef651fde7c7b7f52518ccc1"
OLD_QA_SHA256 = "2803afc5a983408a3ed4ddcf94eb402fb4ebb23a28a045566ff70e647c2cbfd7"
FIELD = "StructureTable.id.length"
DEFINITION = "src/ecs/structures.rs:5-9 > src/ecs/table.rs:109 (first packed Column slice length)"
REGISTRY_EPOCH = "owned Lab/Room has authored current scenario plus view feedback and operations"
PINS = {'src/ecs/structures.rs': 'fd4d1b4b245fb16b6106e7e36ff2b44bdff521d320d96f7cdf8780523a9aa04c',
 'src/ecs/table.rs': 'f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2',
 'src/ecs/world.rs': '2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff',
 'src/main.rs': '0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d',
 'src/qa/director.rs': '295e26ba13e812e382075cd48612f62cb7b9a451218d11f61762e202fea37dbe',
 'src/qa/lab.rs': '3217818639d798943af7ff80e6aba5fb3a45c6388c306687b293a2e0aed5d6a5',
 'src/qa/mod.rs': 'c690a8f1b40ebe5569dfbfcc521b015f4927a5d085e7e1077f6c4a40c2a3fb70',
 'src/qa/smoke.rs': '036725dd405521874e43ca931764c2cb7265db3bd345fda1508392be09b17eeb'}
# Exact site => source receiver, local role/condition, unique owned instance and route.
# These are lexical epoch proofs, not observations from a live QA run.
SPEC = {('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::build_at', 521, 19, False, 'borrow', 'structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('w',
                                                                                                                                                       'build-limit-before',
                                                                                                                                                       'any '
                                                                                                                                                       'Build '
                                                                                                                                                       'entry; '
                                                                                                                                                       'before '
                                                                                                                                                       'both '
                                                                                                                                                       'limits '
                                                                                                                                                       '(:522, '
                                                                                                                                                       ':523) '
                                                                                                                                                       'and '
                                                                                                                                                       'any '
                                                                                                                                                       'paid/free '
                                                                                                                                                       'operation; '
                                                                                                                                                       'n '
                                                                                                                                                       'is '
                                                                                                                                                       'pre-count',
                                                                                                                                                       'Lab.world '
                                                                                                                                                       'via '
                                                                                                                                                       'w '
                                                                                                                                                       'at '
                                                                                                                                                       ':520',
                                                                                                                                                       'QA(a '
                                                                                                                                                       'standalone '
                                                                                                                                                       'Lab; '
                                                                                                                                                       'either '
                                                                                                                                                       'Room.frame:236 '
                                                                                                                                                       '> '
                                                                                                                                                       'execute:135,196 '
                                                                                                                                                       '> '
                                                                                                                                                       'Lab.run:558 '
                                                                                                                                                       '> '
                                                                                                                                                       'Build:862, '
                                                                                                                                                       'or '
                                                                                                                                                       'Room.route_game:351 '
                                                                                                                                                       '> '
                                                                                                                                                       'director:338 '
                                                                                                                                                       '> '
                                                                                                                                                       'Lab.place:83,89); '
                                                                                                                                                       'alias '
                                                                                                                                                       'at '
                                                                                                                                                       ':520; '
                                                                                                                                                       'local '
                                                                                                                                                       'table '
                                                                                                                                                       'before/after '
                                                                                                                                                       'only',
                                                                                                                                                       '7c292561c0032889d7849e3e3c5c5751303971be297bebcebd3aa7621cd91684'),
 ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::build_at', 545, 24, False, 'borrow', 'structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('self.world',
                                                                                                                                                       'build-growth-check',
                                                                                                                                                       'only '
                                                                                                                                                       'after '
                                                                                                                                                       'both '
                                                                                                                                                       'limits '
                                                                                                                                                       'passed '
                                                                                                                                                       'and '
                                                                                                                                                       'either '
                                                                                                                                                       'paid '
                                                                                                                                                       ':526->command:415 '
                                                                                                                                                       'or '
                                                                                                                                                       'free '
                                                                                                                                                       'authoritative '
                                                                                                                                                       ':536->:538/:540 '
                                                                                                                                                       'returned; '
                                                                                                                                                       'read '
                                                                                                                                                       'runs '
                                                                                                                                                       'on '
                                                                                                                                                       'success '
                                                                                                                                                       'and '
                                                                                                                                                       'in-place/blocked/no-growth '
                                                                                                                                                       'response; '
                                                                                                                                                       ':551 '
                                                                                                                                                       'propagates '
                                                                                                                                                       'failure',
                                                                                                                                                       'same '
                                                                                                                                                       'Lab.world '
                                                                                                                                                       'as '
                                                                                                                                                       ':521',
                                                                                                                                                       'QA(a '
                                                                                                                                                       'standalone '
                                                                                                                                                       'Lab; '
                                                                                                                                                       'either '
                                                                                                                                                       'Room.frame:236 '
                                                                                                                                                       '> '
                                                                                                                                                       'execute:135,196 '
                                                                                                                                                       '> '
                                                                                                                                                       'Lab.run:558 '
                                                                                                                                                       '> '
                                                                                                                                                       'Build:862, '
                                                                                                                                                       'or '
                                                                                                                                                       'Room.route_game:351 '
                                                                                                                                                       '> '
                                                                                                                                                       'director:338 '
                                                                                                                                                       '> '
                                                                                                                                                       'Lab.place:83,89); '
                                                                                                                                                       'alias '
                                                                                                                                                       'at '
                                                                                                                                                       ':520; '
                                                                                                                                                       'local '
                                                                                                                                                       'table '
                                                                                                                                                       'before/after '
                                                                                                                                                       'only',
                                                                                                                                                       '4911e14ec31c058048e942ed25f2ab5f2885ff141332f7e5761757c69f44932a'),
 ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 864, 26, False, 'borrow', 'structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('w',
                                                                                                                                                  'row-cap-before',
                                                                                                                                                  'Row '
                                                                                                                                                  'arm '
                                                                                                                                                  ':863; '
                                                                                                                                                  'first '
                                                                                                                                                  '<992 '
                                                                                                                                                  'gate, '
                                                                                                                                                  'before '
                                                                                                                                                  'all '
                                                                                                                                                  'placements, '
                                                                                                                                                  'evaluated '
                                                                                                                                                  'on '
                                                                                                                                                  'cap '
                                                                                                                                                  'refusal',
                                                                                                                                                  'Lab.world '
                                                                                                                                                  'alias '
                                                                                                                                                  'at '
                                                                                                                                                  ':561',
                                                                                                                                                  'QA '
                                                                                                                                                  'Room.frame:236 '
                                                                                                                                                  '> '
                                                                                                                                                  'execute:135,196 '
                                                                                                                                                  '> '
                                                                                                                                                  'Lab.run:558; '
                                                                                                                                                  'w=&mut '
                                                                                                                                                  'self.world '
                                                                                                                                                  'at '
                                                                                                                                                  ':561; '
                                                                                                                                                  'Remove '
                                                                                                                                                  'uses '
                                                                                                                                                  's=&mut '
                                                                                                                                                  'w.structures '
                                                                                                                                                  ':880',
                                                                                                                                                  '2135020a17726093c20521414c244823648cb2a82bb8bfcbd2bcbb705528d226'),
 ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 865, 32, False, 'borrow', 'structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('w',
                                                                                                                                                  'row-baseline',
                                                                                                                                                  'only '
                                                                                                                                                  'after '
                                                                                                                                                  ':864 '
                                                                                                                                                  'gate, '
                                                                                                                                                  'before '
                                                                                                                                                  ':866-874 '
                                                                                                                                                  'nine '
                                                                                                                                                  'requested '
                                                                                                                                                  'wall '
                                                                                                                                                  'slots '
                                                                                                                                                  '(-4..=4); '
                                                                                                                                                  'no '
                                                                                                                                                  'intervening '
                                                                                                                                                  'mutator '
                                                                                                                                                  'between '
                                                                                                                                                  'pre-reads',
                                                                                                                                                  'same '
                                                                                                                                                  'Lab.world '
                                                                                                                                                  'as '
                                                                                                                                                  ':864',
                                                                                                                                                  'QA '
                                                                                                                                                  'Room.frame:236 '
                                                                                                                                                  '> '
                                                                                                                                                  'execute:135,196 '
                                                                                                                                                  '> '
                                                                                                                                                  'Lab.run:558; '
                                                                                                                                                  'w=&mut '
                                                                                                                                                  'self.world '
                                                                                                                                                  'at '
                                                                                                                                                  ':561; '
                                                                                                                                                  'Remove '
                                                                                                                                                  'uses '
                                                                                                                                                  's=&mut '
                                                                                                                                                  'w.structures '
                                                                                                                                                  ':880',
                                                                                                                                                  '2b13c763dcbafcd9fda884ed69386672093371c88cb6d84b085eb8bbdf13a3cd'),
 ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 875, 27, False, 'borrow', 'structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('w',
                                                                                                                                                  'row-delta-post',
                                                                                                                                                  'after '
                                                                                                                                                  ':866-874 '
                                                                                                                                                  'returns; '
                                                                                                                                                  'len-before '
                                                                                                                                                  'computed '
                                                                                                                                                  'before '
                                                                                                                                                  ':876 '
                                                                                                                                                  '>0 '
                                                                                                                                                  'refusal, '
                                                                                                                                                  'so '
                                                                                                                                                  'read '
                                                                                                                                                  'on '
                                                                                                                                                  'zero '
                                                                                                                                                  'additions '
                                                                                                                                                  'too; '
                                                                                                                                                  'never '
                                                                                                                                                  'presume '
                                                                                                                                                  'all '
                                                                                                                                                  'nine '
                                                                                                                                                  'successful',
                                                                                                                                                  'same '
                                                                                                                                                  'Lab.world '
                                                                                                                                                  'as '
                                                                                                                                                  ':865',
                                                                                                                                                  'QA '
                                                                                                                                                  'Room.frame:236 '
                                                                                                                                                  '> '
                                                                                                                                                  'execute:135,196 '
                                                                                                                                                  '> '
                                                                                                                                                  'Lab.run:558; '
                                                                                                                                                  'w=&mut '
                                                                                                                                                  'self.world '
                                                                                                                                                  'at '
                                                                                                                                                  ':561; '
                                                                                                                                                  'Remove '
                                                                                                                                                  'uses '
                                                                                                                                                  's=&mut '
                                                                                                                                                  'w.structures '
                                                                                                                                                  ':880',
                                                                                                                                                  '960836c34f0f07806bd20a9de0be05bb102e8cafa2d214ccfabab25d00f7a151'),
 ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 881, 30, False, 'borrow', '~structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('s',
                                                                                                                                                   'remove-baseline',
                                                                                                                                                   'Remove '
                                                                                                                                                   'or '
                                                                                                                                                   'ClearStructures '
                                                                                                                                                   'pre-retain '
                                                                                                                                                   ':883 '
                                                                                                                                                   'and '
                                                                                                                                                   'pre-contributor '
                                                                                                                                                   'prune '
                                                                                                                                                   ':887, '
                                                                                                                                                   'same '
                                                                                                                                                   'table',
                                                                                                                                                   'struct '
                                                                                                                                                   'alias '
                                                                                                                                                   'from '
                                                                                                                                                   'Lab.world '
                                                                                                                                                   'via '
                                                                                                                                                   'w:561 '
                                                                                                                                                   'and '
                                                                                                                                                   's:880',
                                                                                                                                                   'QA '
                                                                                                                                                   'Room.frame:236 '
                                                                                                                                                   '> '
                                                                                                                                                   'execute:135,196 '
                                                                                                                                                   '> '
                                                                                                                                                   'Lab.run:558; '
                                                                                                                                                   'w=&mut '
                                                                                                                                                   'self.world '
                                                                                                                                                   'at '
                                                                                                                                                   ':561; '
                                                                                                                                                   'Remove '
                                                                                                                                                   'uses '
                                                                                                                                                   's=&mut '
                                                                                                                                                   'w.structures '
                                                                                                                                                   ':880',
                                                                                                                                                   'b861b3267783b62cb647a6c162bfc72a5dc2db3969c812a2ceb2838aca820f4b'),
 ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 888, 33, False, 'borrow', '~structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('s',
                                                                                                                                                   'remove-guard-post',
                                                                                                                                                   'after '
                                                                                                                                                   'retain/pruning '
                                                                                                                                                   ':883/:887; '
                                                                                                                                                   'read '
                                                                                                                                                   'on '
                                                                                                                                                   'both '
                                                                                                                                                   'unchanged/refusal '
                                                                                                                                                   'and '
                                                                                                                                                   'decreased/success '
                                                                                                                                                   'branches; '
                                                                                                                                                   ':888 '
                                                                                                                                                   '? '
                                                                                                                                                   'propagates '
                                                                                                                                                   'unchanged/refusal',
                                                                                                                                                   'same '
                                                                                                                                                   'Lab.world '
                                                                                                                                                   'structure '
                                                                                                                                                   'alias '
                                                                                                                                                   's',
                                                                                                                                                   'QA '
                                                                                                                                                   'Room.frame:236 '
                                                                                                                                                   '> '
                                                                                                                                                   'execute:135,196 '
                                                                                                                                                   '> '
                                                                                                                                                   'Lab.run:558; '
                                                                                                                                                   'w=&mut '
                                                                                                                                                   'self.world '
                                                                                                                                                   'at '
                                                                                                                                                   ':561; '
                                                                                                                                                   'Remove '
                                                                                                                                                   'uses '
                                                                                                                                                   's=&mut '
                                                                                                                                                   'w.structures '
                                                                                                                                                   ':880',
                                                                                                                                                   '1002077f0144647ac9b230a9288e7a5ea6f6c7192032078d5c3ea24154b1a94e'),
 ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 889, 60, False, 'borrow', '~structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('s',
                                                                                                                                                   'remove-success-delta',
                                                                                                                                                   'only '
                                                                                                                                                   'on '
                                                                                                                                                   ':888 '
                                                                                                                                                   'before '
                                                                                                                                                   '> '
                                                                                                                                                   'len, '
                                                                                                                                                   'after '
                                                                                                                                                   'retain/prune, '
                                                                                                                                                   'reports '
                                                                                                                                                   'difference; '
                                                                                                                                                   'never '
                                                                                                                                                   'read '
                                                                                                                                                   ':889 '
                                                                                                                                                   'on '
                                                                                                                                                   'failed '
                                                                                                                                                   ':888',
                                                                                                                                                   'same '
                                                                                                                                                   'Lab.world '
                                                                                                                                                   'structure '
                                                                                                                                                   'alias '
                                                                                                                                                   's',
                                                                                                                                                   'QA '
                                                                                                                                                   'Room.frame:236 '
                                                                                                                                                   '> '
                                                                                                                                                   'execute:135,196 '
                                                                                                                                                   '> '
                                                                                                                                                   'Lab.run:558; '
                                                                                                                                                   'w=&mut '
                                                                                                                                                   'self.world '
                                                                                                                                                   'at '
                                                                                                                                                   ':561; '
                                                                                                                                                   'Remove '
                                                                                                                                                   'uses '
                                                                                                                                                   's=&mut '
                                                                                                                                                   'w.structures '
                                                                                                                                                   ':880',
                                                                                                                                                   'ee0852fb508db43fd3095925ac2096177af3a8ecc11ddb30f584ed5e8026bf23'),
 ('Anti_VS', 'src/qa/smoke.rs', 'qa::smoke::director_path::{closure#0}', 385, 34, False, 'borrow', 'structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('r.lab.world',
                                                                                                                                                                        'director-baseline',
                                                                                                                                                                        'after '
                                                                                                                                                                        'local '
                                                                                                                                                                        'UI '
                                                                                                                                                                        'setup '
                                                                                                                                                                        ':375-384, '
                                                                                                                                                                        'before '
                                                                                                                                                                        'altar '
                                                                                                                                                                        'selection '
                                                                                                                                                                        'click '
                                                                                                                                                                        ':386 '
                                                                                                                                                                        'and '
                                                                                                                                                                        'invalid '
                                                                                                                                                                        'location/action '
                                                                                                                                                                        ':388',
                                                                                                                                                                        'Room '
                                                                                                                                                                        'owns '
                                                                                                                                                                        'Lab.world '
                                                                                                                                                                        'at '
                                                                                                                                                                        ':294 '
                                                                                                                                                                        'originating '
                                                                                                                                                                        ':13',
                                                                                                                                                                        'QA '
                                                                                                                                                                        '--smoke; '
                                                                                                                                                                        'mod:389 '
                                                                                                                                                                        '> '
                                                                                                                                                                        'smoke.run:13 '
                                                                                                                                                                        '> '
                                                                                                                                                                        'director_path:21/294 '
                                                                                                                                                                        'when '
                                                                                                                                                                        'applicable; '
                                                                                                                                                                        'Room.lab.world. '
                                                                                                                                                                        'hit '
                                                                                                                                                                        'executes '
                                                                                                                                                                        'Room '
                                                                                                                                                                        'frame '
                                                                                                                                                                        '(228->224/225); '
                                                                                                                                                                        'no '
                                                                                                                                                                        'live '
                                                                                                                                                                        'application '
                                                                                                                                                                        'route',
                                                                                                                                                                        'cf59d2766d934e85155f4d9525de227a954ba205fe8e852d6b5654b2d54632e4'),
 ('Anti_VS', 'src/qa/smoke.rs', 'qa::smoke::director_path::{closure#0}', 389, 28, False, 'borrow', 'structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('r.lab.world',
                                                                                                                                                                        'director-refusal-unchanged',
                                                                                                                                                                        'after '
                                                                                                                                                                        'altar '
                                                                                                                                                                        'selection '
                                                                                                                                                                        'at '
                                                                                                                                                                        ':386 '
                                                                                                                                                                        'and '
                                                                                                                                                                        'click '
                                                                                                                                                                        'into '
                                                                                                                                                                        'tray '
                                                                                                                                                                        'header '
                                                                                                                                                                        ':388; '
                                                                                                                                                                        'assertion '
                                                                                                                                                                        'compares '
                                                                                                                                                                        'unchanged '
                                                                                                                                                                        'count '
                                                                                                                                                                        'and '
                                                                                                                                                                        ':390 '
                                                                                                                                                                        'separately '
                                                                                                                                                                        'verifies '
                                                                                                                                                                        'placing '
                                                                                                                                                                        'still '
                                                                                                                                                                        'Some(1)',
                                                                                                                                                                        'same '
                                                                                                                                                                        'Room '
                                                                                                                                                                        'and '
                                                                                                                                                                        'same '
                                                                                                                                                                        'baseline '
                                                                                                                                                                        ':385',
                                                                                                                                                                        'QA '
                                                                                                                                                                        '--smoke; '
                                                                                                                                                                        'mod:389 '
                                                                                                                                                                        '> '
                                                                                                                                                                        'smoke.run:13 '
                                                                                                                                                                        '> '
                                                                                                                                                                        'director_path:21/294 '
                                                                                                                                                                        'when '
                                                                                                                                                                        'applicable; '
                                                                                                                                                                        'Room.lab.world. '
                                                                                                                                                                        'hit '
                                                                                                                                                                        'executes '
                                                                                                                                                                        'Room '
                                                                                                                                                                        'frame '
                                                                                                                                                                        '(228->224/225); '
                                                                                                                                                                        'no '
                                                                                                                                                                        'live '
                                                                                                                                                                        'application '
                                                                                                                                                                        'route',
                                                                                                                                                                        'b195d5b64c97407a99639ec4575d86d64bf8f28b20f7048c8a2b87039aa03e1f'),
 ('Anti_VS', 'src/qa/smoke.rs', 'qa::smoke::director_path::{closure#0}', 404, 28, False, 'borrow', 'structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('r.lab.world',
                                                                                                                                                                        'director-valid-plus-one',
                                                                                                                                                                        'after '
                                                                                                                                                                        'failed/cancelled '
                                                                                                                                                                        'interaction '
                                                                                                                                                                        ':389-400 '
                                                                                                                                                                        'and '
                                                                                                                                                                        'reselect '
                                                                                                                                                                        ':402 '
                                                                                                                                                                        '/ '
                                                                                                                                                                        'valid '
                                                                                                                                                                        'click '
                                                                                                                                                                        ':403; '
                                                                                                                                                                        'asserts '
                                                                                                                                                                        '+1; '
                                                                                                                                                                        'points '
                                                                                                                                                                        'costs '
                                                                                                                                                                        'and '
                                                                                                                                                                        'mark '
                                                                                                                                                                        'assertions '
                                                                                                                                                                        ':405/:406 '
                                                                                                                                                                        'are '
                                                                                                                                                                        'separate, '
                                                                                                                                                                        'no '
                                                                                                                                                                        'runtime '
                                                                                                                                                                        'assertion '
                                                                                                                                                                        'results',
                                                                                                                                                                        'same '
                                                                                                                                                                        'Room '
                                                                                                                                                                        'and '
                                                                                                                                                                        'same '
                                                                                                                                                                        'baseline '
                                                                                                                                                                        ':385',
                                                                                                                                                                        'QA '
                                                                                                                                                                        '--smoke; '
                                                                                                                                                                        'mod:389 '
                                                                                                                                                                        '> '
                                                                                                                                                                        'smoke.run:13 '
                                                                                                                                                                        '> '
                                                                                                                                                                        'director_path:21/294 '
                                                                                                                                                                        'when '
                                                                                                                                                                        'applicable; '
                                                                                                                                                                        'Room.lab.world. '
                                                                                                                                                                        'hit '
                                                                                                                                                                        'executes '
                                                                                                                                                                        'Room '
                                                                                                                                                                        'frame '
                                                                                                                                                                        '(228->224/225); '
                                                                                                                                                                        'no '
                                                                                                                                                                        'live '
                                                                                                                                                                        'application '
                                                                                                                                                                        'route',
                                                                                                                                                                        '1e17d118cad6c811a8532e07a281ba1c9fc4ef009373d4bb40bbc326fb983497'),
 ('Anti_VS', 'src/qa/smoke.rs', 'qa::smoke::run::{closure#0}', 126, 33, False, 'borrow', 'structures', 'anti_vs_sim::ecs::structures::StructureTable::len'): ('r.lab.world',
                                                                                                                                                              'snap-log',
                                                                                                                                                              'Snap '
                                                                                                                                                              'arm '
                                                                                                                                                              ':118; '
                                                                                                                                                              'after '
                                                                                                                                                              'same '
                                                                                                                                                              'Room '
                                                                                                                                                              'frame '
                                                                                                                                                              ':119 '
                                                                                                                                                              'and '
                                                                                                                                                              'PNG '
                                                                                                                                                              'export '
                                                                                                                                                              ':120, '
                                                                                                                                                              'log '
                                                                                                                                                              'current '
                                                                                                                                                              'structures '
                                                                                                                                                              'count '
                                                                                                                                                              'only',
                                                                                                                                                              'Room '
                                                                                                                                                              'owns '
                                                                                                                                                              'Lab.world '
                                                                                                                                                              'rooted '
                                                                                                                                                              'at '
                                                                                                                                                              ':13',
                                                                                                                                                              'QA '
                                                                                                                                                              '--smoke; '
                                                                                                                                                              'mod:389 '
                                                                                                                                                              '> '
                                                                                                                                                              'smoke.run:13 '
                                                                                                                                                              '> '
                                                                                                                                                              'director_path:21/294 '
                                                                                                                                                              'when '
                                                                                                                                                              'applicable; '
                                                                                                                                                              'Room.lab.world. '
                                                                                                                                                              'hit '
                                                                                                                                                              'executes '
                                                                                                                                                              'Room '
                                                                                                                                                              'frame '
                                                                                                                                                              '(228->224/225); '
                                                                                                                                                              'no '
                                                                                                                                                              'live '
                                                                                                                                                              'application '
                                                                                                                                                              'route',
                                                                                                                                                              'bd6d604265dc016bdf48ff8a6462c1fa6361a54a2bc07cd0dea0773ce9954772')}
CARRIERS = (('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::build_at', 520, 22, False, 'borrow-mut', '*', ''),
 ('Anti_VS',
  'src/qa/lab.rs',
  'qa::lab::Lab::build_at',
  536,
  13,
  False,
  'borrow-mut',
  '*',
  'anti_vs_sim::ecs::world::World::run_authoritative'),
 ('Anti_VS',
  'src/qa/lab.rs',
  'qa::lab::Lab::command',
  415,
  62,
  False,
  'borrow-mut',
  '*',
  'anti_vs_sim::authority::execute_command_with_presentation'),
 ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 561, 22, False, 'borrow-mut', '*', ''),
 ('Anti_VS',
  'src/qa/lab.rs',
  'qa::lab::Lab::run',
  866,
  17,
  False,
  'borrow-mut',
  '*',
  'anti_vs_sim::ecs::world::World::run_authoritative'),
 ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 880, 32, False, 'borrow-mut', 'structures', ''),
 ('Anti_VS',
  'src/qa/lab.rs',
  'qa::lab::Lab::run',
  883,
  17,
  False,
  'borrow-mut',
  '~structures',
  'anti_vs_sim::ecs::structures::StructureTable::retain'),
 ('Anti_VS',
  'src/qa/lab.rs',
  'qa::lab::Lab::run',
  887,
  19,
  False,
  'borrow-mut',
  'structure_contributors',
  'std::collections::HashMap::<K, V, S, A>::retain'),
 ('Anti_VS',
  'src/qa/lab.rs',
  'qa::lab::Lab::run::{closure#3}',
  887,
  57,
  False,
  'borrow',
  '~structures.id',
  'core::slice::<impl [T]>::contains'))
_TOKEN = object()

def h(b):
    return sha256(b).hexdigest()

def expected():
    return {s: frozenset({(PHASE, DATASET)}) for s in SPEC}

@dataclass(frozen=True, slots=True)
class BoundCardinality(Mapping):
    _issuer: object
    _sites: tuple

    def __post_init__(self):
        require(self._issuer is _TOKEN and len(self._sites) == 12 and
                set(self._sites) == set(SPEC) and all(hasattr(s, "mode") for s in self._sites),
                "unverified QA Structure12 typed binding")

    def __iter__(self):
        return iter(self._sites)

    def __len__(self):
        return len(self._sites)

    def __getitem__(self, k):
        if k not in SPEC:
            raise KeyError(k)
        return frozenset({(PHASE, DATASET)})

def _bound(sites):
    selected = tuple(s for s in sites if tuple(s) in SPEC)
    require(len(selected) == 12 and all(sites[s] == BOTH for s in selected),
            "QA Structure12 fixture cfg at typed terminal")
    return BoundCardinality(_TOKEN, selected)

def require_group(g, sites):
    require(type(g) is BoundCardinality and g._issuer is _TOKEN and
            dict(g) == expected() and all(sites.get(s) == BOTH for s in g),
            "non-exact authenticated QA Structure12 group")

def require_binding(s, p, tags):
    require(tuple(s) in SPEC and p == frozenset({(PHASE, DATASET)}) and tags == BOTH,
            "invalid QA Structure12 terminal / owner / native and test tags")

def sources(root=ROOT):
    root = root.resolve(strict=True)
    result = {}
    for name in PINS:
        path = root / name
        require(path.resolve(strict=True) == path and path.is_file() and not path.is_symlink() and
                path.is_relative_to(root / "src"), "QA Structure12 escaped source")
        result[name] = path.read_bytes()
    return result

def check_source(blobs):
    require(set(blobs) == set(PINS) and all(h(blobs[n]) == dig for n,dig in PINS.items()),
            "QA Structure12 stale source/owner/epoch pin")
    ts = {n:b.decode().splitlines() for n,b in blobs.items()}
    def line(p,n):
        return ts[p][n-1]
    st, table, world = "src/ecs/structures.rs", "src/ecs/table.rs", "src/ecs/world.rs"
    lab, smoke = "src/qa/lab.rs", "src/qa/smoke.rs"
    for file,n,fragment in (
        (st,5,"packed_table!"), (st,6,"StructureTable, StructureEntity"), (st,8,"id: usize,"),
        (table,6,"pub struct Column<T>(pub(super) Vec<T>);"), (table,9,"type Target = [T];"),
        (table,33,"pub $first: $crate::ecs::table::Column<$first_ty>,"),
        (table,109,"pub fn len(&self) -> usize { self.$first.len() }"),
        (world,446,"pub structures: super::structures::StructureTable,"),
        ("src/main.rs",74,"qa-panel"), ("src/main.rs",76,"qa::start();"),
        ("src/qa/mod.rs",16,'s == "--smoke"'), ("src/qa/mod.rs",196,"self.lab.run(act)"),
        ("src/qa/mod.rs",377,"let mut room = Room {"), ("src/qa/mod.rs",389,"smoke::run(&mut room).await;"),
        ("src/qa/director.rs",89,"self.build_at(tier == 0, true, tier, snapped)"),
        (lab,160,"pub world: World,"), (lab,520,"let w = &mut self.world;"),
        (lab,522,"insist(n < 1000"), (lab,523,"insist(wall || tier <= 16"),
        (lab,526,"self.command(Command::PlaceStructure {"), (lab,536,"w.run_authoritative(|w| {"),
        (lab,551,")?;"), (lab,561,"let w = &mut self.world;"),
        (lab,862,"self.build_at(wall, paid, self.tier, self.mark)"),
        (lab,864,"insist(w.structures.len() < 992,"), (lab,867,"for k in -4..=4"),
        (lab,876,"insist(n > 0"), (lab,880,"let s = &mut w.structures;"),
        (lab,883,"s.retain(|e| {"), (lab,887,"w.structure_contributors.retain"),
        (lab,888,"insist(before > s.len()"), (smoke,119,"r.frame(pad, get_frame_time());"),
        (smoke,388,"hit(r, vec2(a.center().x, a.y + 24. * s)).await;"),
        (smoke,389,"assert_eq!(r.lab.world.structures.len(), structures);"),
        (smoke,403,"hit(r, valid).await;"), (smoke,404,"assert_eq!(r.lab.world.structures.len(), structures + 1);"),
    ):
        require(fragment in line(file,n), f"QA Structure12 exact source edge {file}:{n}")
    require(line(lab,130).strip()=="if cond { Ok(()) } else { Err(why) }" and line(lab,888).endswith(")?;"),
            "QA Structure12 refusal guard or success-only output drift")
    for s,(recv,role,epoch,owner,route,dig) in SPEC.items():
        n,c=s[3:5]
        text=line(s[1],n)
        value=recv+("" if recv=="s" else ".structures")+".len()"
        require(h(text.encode()) == dig and value in text and c-1 < len(text) and "len()" in text[c-1:],
                "QA Structure12 receiver alias or exact source span")
    return ts

def report():
    header=("target file body line column expanded mode place callee normal_cfg test_cfg direction phase owner mask "
            "field method_definition role epoch owner_root route source_line_sha256")
    rows=["\t".join(header.split())]
    for s,(_,role,epoch,owner,route,dig) in sorted(SPEC.items()):
        rows.append("\t".join(map(str,(*s,NORMAL,NORMAL,"R",PHASE,DATASET,MASK,FIELD,DEFINITION,role,epoch,owner,route,dig))))
    return "\n".join(rows)+"\n"

def _archived_keyrow(d):
    return (d["target"],d["file"],d["body"],int(d["line"]),int(d["column"]),d["expanded"]=="True",
            d["mode"],d["place"],d["callee"])

def _verify_prior(checked, diagonal, old):
    require(h(diagonal)==DIAGNOSTICS_SHA256 and h(old)==OLD_QA_SHA256,
            "QA Structure12 old diagnostics / Mob22 report drift")
    d={_archived_keyrow(r):r for r in csv.DictReader(StringIO(diagonal.decode()),delimiter="\t")
       if _archived_keyrow(r) in SPEC}
    require(set(d)==set(SPEC) and all((r["queue"],r["status"],r["normal_cfg"],r["direction"],r["phase"],
            r["owner"],r["mask"]) == ("qa","review-borrow",NORMAL,"-","-","-","-") for r in d.values()),
            "QA Structure12 prior diagnostic disposition")
    mob={_archived_keyrow(r) for r in csv.DictReader(StringIO(old.decode()),delimiter="\t")}
    require(mob==set(mob_scope.TERMINALS)==set(checked.get("qa_cardinality",{})) and len(mob)==22 and
            len(checked.get("diagnostics",{}))==86 and not set(SPEC)&mob,
            "QA Structure12 old Mob22 / QA86 fixture partition")
    require(all(links=={(PHASE,DATASET)} for kind in ("diagnostics","qa_cardinality") for links in checked[kind].values()),
            "QA Structure12 old fixture owner drift")

def _require_batch(sites):
    rows=[]; groups=Counter()
    for site,p in sites.items():
        suffix=METHOD.search(site.call)
        if site.mode!="borrow" or site.expanded or not any(t.isupper() for t in p) or suffix is None:
            continue
        groups[suffix.groups()]+=1
        rows.append("\t".join(map(str,(*site,",".join(sorted(p))))))
    require(groups == {("Mob","len"):43,("Mob","is_empty"):2,("Structure","len"):16} and
            h(("\n".join(sorted(rows))+"\n").encode())==NORMAL_61_SHA256,
            "QA Structure12 paired 61-key fixed normal-scope digest")

def _owners(data, registry, phases):
    qa.check_owner(data,registry,phases)
    p=phases[PHASE]
    q=next(x for x in registry["systems"] if x["id"]==PHASE)
    b=next(x for x in registry["dataset_system_join"] if x["dataset"]==DATASET)
    dataset=next(x for x in data["datasets"] if x["id"]==DATASET)
    require(p==q and p["reads"].count(MASK)==p["resources"].count(DATASET)==b["systems"].count(PHASE)==1 and
            p["source_epoch"]==REGISTRY_EPOCH and p["cfg"].startswith("standalone qa-panel without Iroh;") and
            "separate World entirely from live runtime" in dataset["owner_key_lifetime"]["lifetime_phase"],
            "QA Structure12 exact reciprocal fixture owner, read mask or epoch")

def resolve(*,sites,pending,units,tags,phases,data,registry,linked,previous,blobs,diagnostics,mob22,approved):
    check_source(blobs)
    require(approved==report().encode(),"QA Structure12 reviewed role, receiver, direction or epoch drift")
    _owners(data,registry,phases)
    require(mob_scope.lanes(units,tags)==BOTH,"QA Structure12 invalid standalone profile lanes")
    _verify_prior(previous,diagnostics,mob22)
    _require_batch(sites)
    require(all(sites.get(k)==BOTH for k in CARRIERS),
            "QA Structure12 exact caller/root / alias/guard context")
    seen={s for grp in previous.values() for s in grp}
    require(all(pending.get(k)=="borrow" and not linked.get(k) and k not in seen for k in SPEC),
            "QA Structure12 prior or stale pending typed read")
    bound=_bound(sites)
    require_group(bound,sites)
    return report(),bound
