"""Exact reviewed R Health.current subset; no global rights or behaviour change.
Evidence: accepted HealthAlive36 paired semantic dossier 1515d289, frozen authority snapshot 05287899.
"""
_CFG_0 = tuple('N00,N01,N02,N03,N04,N05,N06,N07,N08,N09,N10,N11,N12,N13,N14,N15,N16,N17,N18,N19,N20,N21,N22,N23,N24,N25,N26,N27,N28,N29,N30,N31,N32,N33,N34,N35,N36,N37,N38,N39,N40,N41,N42,N43,N44,N45,N46,N47,N48,N49,N50,N51,N52,N53,N54,N55,N56,N57,N58,N59,N60,N61,N62,N63,n00,n01,n02,n03,n04,n05,n06,n07,n08,n09,n10,n11,n12,n13,n14,n15,n16,n17,n18,n19,n20,n21,n22,n23,n24,n25,n26,n27,n28,n29,n30,n31,n32,n33,n34,n35,n36,n37,n38,n39,n40,n41,n42,n43,n44,n45,n46,n47,n48,n49,n50,n51,n52,n53,n54,n55,n56,n57,n58,n59,n60,n61,n62,n63'.split(','))
_CFG_1 = tuple('N24,N25,N26,N27,N28,N29,N30,N31,N56,N57,N58,N59,N60,N61,N62,N63,n24,n25,n26,n27,n28,n29,n30,n31,n56,n57,n58,n59,n60,n61,n62,n63'.split(','))
KEYS_SHA = '08cdad1134d7ad426e4dcdf2202202c5e35c3c4597ecbd1b269669ce6a4e2daa'
PIN = {
    'src/ai/sensors.rs': ('6c8d88eef5802f847280e46c79653bf2ae352844d33eead83a836311905d88a7', '97db0661e83f060d9d54e7a85a3c8d3520a77e8ca660b8833568be181731ace4'),
    'src/ai/simulation.rs': ('6d1e29a453dea40443507f99cd3d9009ef1e07aefde0dfaa09205c0b7ba67ca4', '46cb0191d27acf46ed3657100d110eaee484c220741ee4e90c32351100167c8f'),
    'src/content/structures.rs': ('13b01a79a772b7a3c111ee926ccdd96d4adba170272b2d3e55976837381206c0', 'c143623e7f9adb4b98d36e588478326959646f891f696a1c39195cd26efe3214'),
    'src/ecs/bosses.rs': ('53e3596873364e643fc863bc1fc9503a40d0282e4fe4ea016bd7e022c2cbdce2', '00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30'),
    'src/ecs/components/combat.rs': ('48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4', 'c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2'),
    'src/ecs/mobs.rs': ('1f5e54c20135b345e827839e649f0ed1e6a47f1bb906d29e1aedcfcdc5d921ec', '33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd'),
    'src/ecs/structures.rs': ('fd4d1b4b245fb16b6106e7e36ff2b44bdff521d320d96f7cdf8780523a9aa04c', 'bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985'),
    'src/ecs/systems/boss_ai.rs': ('09ec6bd8ae29c30af9911d240aaf96971416781a96d6bc4189b7317371dfb650', '7f66fee29627e8f25b08be6374e5c99bf10c09170412a46d3dc85061d272847c'),
    'src/ecs/systems/combat.rs': ('a08aaa17cea92f92a81a5880dfa837eb35afbadcb4e2685c2dd97fc4b1583f88', '549515559c51a57720fb3bb27af710e4d66c032fc93c310a867a02dd91bbd6cb'),
    'src/ecs/systems/coop.rs': ('f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53', 'f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7'),
    'src/ecs/systems/meditation.rs': ('4f17bddc9970c4b69334c824eac1f17819b63379d4c6b8cd7de8ee47460793d2', 'f42a2154e0b6283c53601001b29527a85b2890f9161829cbdd2b14e782434c09'),
    'src/ecs/systems/movement.rs': ('4abdb73b29f1c024dcd2493a8d417ab12a9435f8968127003b44f35f698fe8ce', '81e3dbe7fdfb69b4b812decb615ef38bd57dfd0e5974f934ee2357a636469a38'),
    'src/ecs/systems/skills.rs': ('1f81a4d45a1f27c00f4a14ca9d6b64c001be571a233f54dae5d9e8ef406a8b64', 'b2f4ecac7c042248c8e134be161873a5b80d941fdf3ad9c208c020764af9ca9b'),
    'src/ecs/systems/tick.rs': ('541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18', '3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618'),
    'src/ecs/table.rs': ('f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2', '8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c'),
    'src/ecs/world.rs': ('2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff', 'd0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8'),
    'src/qa/lab.rs': ('3217818639d798943af7ff80e6aba5fb3a45c6388c306687b293a2e0aed5d6a5', '3217818639d798943af7ff80e6aba5fb3a45c6388c306687b293a2e0aed5d6a5'),
}
BOUNDARY = {
    ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 591, 26, False, 'borrow', 'bosses.boss_health[]', 'anti_vs_sim::ecs::components::combat::Health::is_alive'): ('DIAGNOSTIC_ONLY', _CFG_1, ()),
    ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 933, 26, False, 'borrow', 'bosses.boss_health[]', 'anti_vs_sim::ecs::components::combat::Health::is_alive'): ('DIAGNOSTIC_ONLY', _CFG_1, ()),
    ('Anti_VS', 'src/qa/lab.rs', 'qa::lab::Lab::run', 982, 26, False, 'borrow', 'bosses.boss_health[]', 'anti_vs_sim::ecs::components::combat::Health::is_alive'): ('DIAGNOSTIC_ONLY', _CFG_1, ()),
    ('anti_vs_sim', 'src/ai/sensors.rs', 'ai::sensors::extract_boss_observations_with_scratch', 444, 59, False, 'borrow', '~structures.health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ai/sensors.rs', 'ai::sensors::extract_boss_observations_with_scratch', 457, 16, False, 'borrow', '~structures.health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ai/sensors.rs', 'ai::sensors::extract_director_observations', 1156, 150, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ai/sensors.rs', 'ai::sensors::extract_director_observations::{closure#5}', 1575, 16, False, 'borrow', '~structures.health[]', 'ecs::components::combat::Health::is_alive'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_headless_simulation_inner', 222, 35, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/content/structures.rs', 'content::structures::find_furthest_altar_spawn', 178, 14, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/content/structures.rs', 'content::structures::find_furthest_altar_spawn', 183, 12, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::resolve_boss_dash_with_presentation', 230, 12, False, 'borrow', '~structures.health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::update_boss_ai_with_presentation', 28, 15, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::update_player_boss_with_presentation', 133, 15, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::apply_damage_to_boss_slot', 368, 55, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('ALREADY_WITNESSED', _CFG_0, (('health', 'P7.combat.director_projectiles', 'kernel.boss.roster'), ('health', 'P7.combat.fifo', 'kernel.boss.roster'), ('health', 'P7.combat.kamikaze', 'kernel.boss.roster'), ('health', 'P7.combat.mob_contacts', 'kernel.boss.roster'))),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::apply_phylactery_revives', 1545, 13, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('ALREADY_WITNESSED', _CFG_0, (('health', 'P1.combat.phylactery', 'kernel.boss.roster'),)),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::boss_slot_is_invulnerable', 297, 6, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('ALREADY_WITNESSED', _CFG_0, (('health', 'P1.combat.fifo', 'kernel.boss.roster'), ('health', 'P7.combat.fifo', 'kernel.boss.roster'))),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::collect_mob_deaths_and_drops::{closure#1}', 1270, 40, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::collect_structure_deaths_and_rewards', 1412, 24, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('ALREADY_WITNESSED', _CFG_0, (('health', 'P1.combat.structure_deaths', 'kernel.boss.roster'),)),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::resolve_mob_contacts', 516, 21, False, 'borrow', '~mobs[].health', 'ecs::components::combat::Health::is_alive'): ('ALREADY_WITNESSED', _CFG_0, (('health', 'P7.combat.mob_contacts', 'kernel.mob.health-status-resistance'),)),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::resolve_structure_contacts', 605, 21, False, 'borrow', '~structures[].health', 'ecs::components::combat::Health::is_alive'): ('ALREADY_WITNESSED', _CFG_0, (('health', 'P1.combat.structures', 'kernel.structures'),)),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 329, 18, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_coop_boss_environment', 444, 13, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('ALREADY_WITNESSED', _CFG_0, (('anchors', 'P1.move.env', 'kernel.boss.roster'),)),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_coop_boss_environment::{closure#1}', 454, 24, False, 'borrow', '~structures.health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_revives_with_presentation', 488, 12, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('ALREADY_WITNESSED', _CFG_0, (('coop_revive', 'P1.rev.commit', 'kernel.boss.roster'),)),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_revives_with_presentation', 491, 50, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('ALREADY_WITNESSED', _CFG_0, (('coop_revive', 'P1.rev.commit', 'kernel.boss.roster'),)),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 75, 20, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 105, 51, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 113, 22, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 118, 36, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/movement.rs', 'ecs::systems::movement::update_movement_with_presentation', 165, 36, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_black_holes_with_presentation', 1991, 16, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_enemy_mob_attacks_with_presentation::{closure#1}', 1679, 26, False, 'borrow', '~bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2343, 16, False, 'borrow', '~mobs[].health', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_world_structures_with_presentation', 1759, 79, False, 'borrow', 'structures.health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_world_structures_with_presentation', 1773, 79, False, 'borrow', 'structures.health[]', 'ecs::components::combat::Health::is_alive'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/world.rs', 'ecs::world::World::nearest_live_boss_pos', 510, 36, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): ('HOLD', _CFG_0, ()),
}
PROPOSAL = {
    ('anti_vs_sim', 'src/ai/sensors.rs', 'ai::sensors::extract_boss_observations_with_scratch', 444, 59, False, 'borrow', '~structures.health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P6.AI1.boss_structure_scratch',
        'owner': 'kernel.structures',
        'role': 'world.structure.health',
        'field': 'StructureTable.health[].current',
        'direction': 'R',
        'guard': 'OBELISK and is_active[slot], evaluate current even when it is zero/negative/NaN; :446 is a different direct read only on true',
        'epoch': 'current due live neural Boss only, before the scratch working-set sorts',
        'slot': 'same enumerate slot as kind, :442 hp and is_active; after inactive short-circuit',
        'excluded': 'no health read on inactive obelisk and no covered :446 duplication',
        'edges': ('tick_boss', 'ai', 'boss_sensor', 'boss_scratch'),
        'anchors': (('src/ai/sensors.rs', 440, 'f4291ca9e93505d73f0356407c275370bf30e47077fe780d64a11af5538abe7a'), ('src/ai/sensors.rs', 441, 'd3881b74fc2cba7c2e2cb4741c14232b1003ab7c4b8b50639bb53f198385309e'), ('src/ai/sensors.rs', 442, 'c61d18d6328ae2627cf91fa5ef7eb429f82e05e9df6cb6689005fed40926d58a'), ('src/ai/sensors.rs', 444, '5ecd8721710342d856738c989f80eb4b6ea8d24f2c0790aedd9870a9a30b9b74'), ('src/ecs/systems/boss_ai.rs', 28, 'f728afef7fdeeed4e297798fcf40ac4682650d9b8f0ff6a37fb268734a7b3899'), ('src/ecs/systems/boss_ai.rs', 38, '7eda0c7f3b0330dee550f771f6bf3d1418e335ba82240fed28b560a74605ed38'), ('src/ecs/systems/boss_ai.rs', 40, '42043ba377fa514bebd28ec1a652f27f38663b363864810c4f1276a85326d5ac'), ('src/ecs/systems/boss_ai.rs', 41, 'ecba1424a10d8a43af8e33c760ef0427f732e915fd28dfab7ef26f36a08ae426'), ('src/ecs/systems/boss_ai.rs', 44, '065f791de733cdaabf05788474a7c24f2ccf534b0e3c4d5c7a8b29a71b7f57c1')),
        'terminal_line_sha': '5ecd8721710342d856738c989f80eb4b6ea8d24f2c0790aedd9870a9a30b9b74',
    },
    ('anti_vs_sim', 'src/ai/sensors.rs', 'ai::sensors::extract_boss_observations_with_scratch', 457, 16, False, 'borrow', '~structures.health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P6.AI1.boss_structure_scratch',
        'owner': 'kernel.structures',
        'role': 'world.structure.health',
        'field': 'StructureTable.health[].current',
        'direction': 'R',
        'guard': 'type maps to an altar tier; current is read before predicate may reject a dead altar; :459 reads are different',
        'epoch': 'current due live neural Boss only, before the scratch working-set sorts',
        'slot': 'same enumerate slot and :456 hp; no stale scratch values',
        'excluded': 'no claims for :459 or cached other roles',
        'edges': ('tick_boss', 'ai', 'boss_sensor', 'boss_scratch'),
        'anchors': (('src/ai/sensors.rs', 440, 'f4291ca9e93505d73f0356407c275370bf30e47077fe780d64a11af5538abe7a'), ('src/ai/sensors.rs', 455, '33c1bed433c87848a7a77ce87b2c09bfbf5209063e0287d91fc91771ad51d896'), ('src/ai/sensors.rs', 456, 'c61d18d6328ae2627cf91fa5ef7eb429f82e05e9df6cb6689005fed40926d58a'), ('src/ai/sensors.rs', 457, '0fa22c3ae2297f9fb44572e233158474a1de8ae937aea788a8e01aaf0541e0d1'), ('src/ecs/systems/boss_ai.rs', 28, 'f728afef7fdeeed4e297798fcf40ac4682650d9b8f0ff6a37fb268734a7b3899'), ('src/ecs/systems/boss_ai.rs', 38, '7eda0c7f3b0330dee550f771f6bf3d1418e335ba82240fed28b560a74605ed38'), ('src/ecs/systems/boss_ai.rs', 40, '42043ba377fa514bebd28ec1a652f27f38663b363864810c4f1276a85326d5ac'), ('src/ecs/systems/boss_ai.rs', 41, 'ecba1424a10d8a43af8e33c760ef0427f732e915fd28dfab7ef26f36a08ae426'), ('src/ecs/systems/boss_ai.rs', 44, '065f791de733cdaabf05788474a7c24f2ccf534b0e3c4d5c7a8b29a71b7f57c1')),
        'terminal_line_sha': '0fa22c3ae2297f9fb44572e233158474a1de8ae937aea788a8e01aaf0541e0d1',
    },
    ('anti_vs_sim', 'src/ai/sensors.rs', 'ai::sensors::extract_director_observations', 1156, 150, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P6.AI1.director_focus',
        'owner': 'kernel.boss.roster',
        'role': 'world.boss.primary',
        'field': 'BossTable.boss_health[].current',
        'direction': 'R',
        'guard': 'unconditional slot-0 predicate on entry to the focus tuple; can be false before ally fallback',
        'epoch': 'ordinary Director dispatch -> synchronous current immutable focus before policy forward',
        'slot': 'primary := row(0), not whichever ally is selected',
        'excluded': 'no fallback ally closure, post-selection HP fraction, sensor audit or QA credit',
        'edges': ('dir_sensor', 'dir_row'),
        'anchors': (('src/ai/simulation.rs', 278, '1af86b4acf6588e02f3db2d08b85c63782e7bf97bf5bcdd5da74d2d889f41ece'), ('src/ai/sensors.rs', 1152, 'a24f65cbf8674f912febd10c77ea0a1c5507a3a7bf90f9788d96a1b3124b1525'), ('src/ai/sensors.rs', 1156, 'c5faa030257acab28b1fce491af28630c7e62b208e57cd1f2e1f2bf3194ba585'), ('src/ai/sensors.rs', 1160, '3458677895fd5055e315eaa6d0de62b5747a088d512030e74a06281d99f0e6b0')),
        'terminal_line_sha': 'c5faa030257acab28b1fce491af28630c7e62b208e57cd1f2e1f2bf3194ba585',
    },
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::resolve_boss_dash_with_presentation', 230, 12, False, 'borrow', '~structures.health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.dec.player',
        'owner': 'kernel.structures',
        'role': 'st@now',
        'field': 'StructureTable.health[].current',
        'direction': 'R',
        'guard': 'input-selected live Boss true dash due at :141; for each visited structure, HP is read before kind/damageable/distance tests',
        'epoch': 'current structures in ordered player decision; earlier phase effects already visible; before same-row take_damage',
        'slot': 'same enumerate slot on structure_type and health; no table mutation before that read for this slot',
        'excluded': 'only player route, not :95 P1.dec.ai which has no st read; no damage/write or wrapper/harness admission',
        'edges': ('tick_boss', 'human', 'human_dash'),
        'anchors': (('src/ecs/systems/tick.rs', 126, '993ff4da69011c83c15013101e1c583597f7fb15ba7165f89662cfce582ee0fe'), ('src/ecs/systems/tick.rs', 162, '94bec69048dd495195248b7b46daa3377d35a3873aaa75cfaf931549ab34e3e7'), ('src/ecs/systems/boss_ai.rs', 141, 'd49bd2b71ff96813ae39a27085e7d2ecb8566d5368da996650ab7c83d3eb1d79'), ('src/ecs/systems/boss_ai.rs', 150, '5564ce62c873027edde7898ff9337538f7fec9d23a5c96108959a7a79a2b0d0d'), ('src/ecs/systems/boss_ai.rs', 228, '2a6e32d9d9b76f66a9ae4e5439c84b34a03d056ffd95399180f92cde0f5c76e3'), ('src/ecs/systems/boss_ai.rs', 229, 'f4291ca9e93505d73f0356407c275370bf30e47077fe780d64a11af5538abe7a'), ('src/ecs/systems/boss_ai.rs', 230, 'bae8e89bc11386ae63e14b7b721e20afe72f8bc69bca74ebcad7f088bfc25486'), ('src/ecs/systems/boss_ai.rs', 231, '662c464a26ac4aa909615f64d803fa1a6257d6fdef309c571403da9f271e8120')),
        'terminal_line_sha': 'bae8e89bc11386ae63e14b7b721e20afe72f8bc69bca74ebcad7f088bfc25486',
    },
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::update_boss_ai_with_presentation', 28, 15, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.dec.ai',
        'owner': 'kernel.boss.roster',
        'role': 'bh@now',
        'field': 'BossTable.boss_health[].current',
        'direction': 'R',
        'guard': 'ordinary None-input AI path, read on every visited actor after common timers, including downed early-return branch',
        'epoch': 'current selected actor in ordered Decisions after timers (not a retained grid or earlier actor snapshot)',
        'slot': 'same actor argument from dense tick roster',
        'excluded': 'no timer/velocity writes or subsequent sensor claim',
        'edges': ('tick_boss', 'ai', 'ai_age'),
        'anchors': (('src/ecs/systems/tick.rs', 126, '993ff4da69011c83c15013101e1c583597f7fb15ba7165f89662cfce582ee0fe'), ('src/ecs/systems/tick.rs', 138, '02adfa75b09bf8f4e597383179f1f0f37fccd7d0e64cb02b3d4a11e05595d45c'), ('src/ecs/systems/tick.rs', 164, 'd625d7ab43bcf189c626b54679f81adacb74686fbda5fbdc2f0269998c95d25b'), ('src/ecs/systems/boss_ai.rs', 27, '2509f6a4df705d5f130a7902bd8c6160014995853e833e332160574269c088d8'), ('src/ecs/systems/boss_ai.rs', 28, 'f728afef7fdeeed4e297798fcf40ac4682650d9b8f0ff6a37fb268734a7b3899'), ('src/ecs/systems/boss_ai.rs', 168, 'da2bfab78399ef7c5489de1df701e3996d183b56b9b7b3c2ce8ecaf60da3b386'), ('src/ecs/systems/boss_ai.rs', 172, '2951861280e92246c71fb2f7af5a07777b5cd3aa01785b887e1803e587504a9b')),
        'terminal_line_sha': 'f728afef7fdeeed4e297798fcf40ac4682650d9b8f0ff6a37fb268734a7b3899',
    },
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::update_player_boss_with_presentation', 133, 15, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.dec.player',
        'owner': 'kernel.boss.roster',
        'role': 'bh@now',
        'field': 'BossTable.boss_health[].current',
        'direction': 'R',
        'guard': 'ordinary Some(input) player path, read after common timers and before downed early return and dash gate',
        'epoch': 'current selected actor, no stale movement state',
        'slot': 'same actor argument from dense tick roster',
        'excluded': 'no timer/velocity/dash changes',
        'edges': ('tick_boss', 'human', 'human_age'),
        'anchors': (('src/ecs/systems/tick.rs', 126, '993ff4da69011c83c15013101e1c583597f7fb15ba7165f89662cfce582ee0fe'), ('src/ecs/systems/tick.rs', 138, '02adfa75b09bf8f4e597383179f1f0f37fccd7d0e64cb02b3d4a11e05595d45c'), ('src/ecs/systems/tick.rs', 162, '94bec69048dd495195248b7b46daa3377d35a3873aaa75cfaf931549ab34e3e7'), ('src/ecs/systems/boss_ai.rs', 132, '2509f6a4df705d5f130a7902bd8c6160014995853e833e332160574269c088d8'), ('src/ecs/systems/boss_ai.rs', 133, 'f728afef7fdeeed4e297798fcf40ac4682650d9b8f0ff6a37fb268734a7b3899'), ('src/ecs/systems/boss_ai.rs', 168, 'da2bfab78399ef7c5489de1df701e3996d183b56b9b7b3c2ce8ecaf60da3b386')),
        'terminal_line_sha': 'f728afef7fdeeed4e297798fcf40ac4682650d9b8f0ff6a37fb268734a7b3899',
    },
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 329, 18, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.skills.meditate',
        'owner': 'kernel.boss.roster',
        'role': 'bh@now',
        'field': 'BossTable.boss_health[].current',
        'direction': 'R',
        'guard': 'each visited dense actor after pending levels and optional death-ray timer; the health predicate is evaluated even when it rejects actor before the Meditation call',
        'epoch': 'current per-actor Skills, after levels and ray timer, before live-only Meditation and personal skills',
        'slot': 'same actor index as checked and passed to :330',
        'excluded': 'no P7 ray phase or additional rows; this group proposes only this exact P1 phase for :329',
        'edges': ('skills', 'med'),
        'anchors': (('src/ecs/systems/tick.rs', 150, 'b47da371144b9432b03a067f46107d4b23edd0c3af1df7eb21eea4ebc96dc890'), ('src/ecs/systems/coop.rs', 320, '993ff4da69011c83c15013101e1c583597f7fb15ba7165f89662cfce582ee0fe'), ('src/ecs/systems/coop.rs', 321, '4393f298d7dc108249f3d02e0f4c09d6a0953af872713c521aa485145a243dc2'), ('src/ecs/systems/coop.rs', 322, '65b899c46ca053284fa2903cf305c5f3287e1cb229a0f81ae79a35e0acde9c90'), ('src/ecs/systems/coop.rs', 329, '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c'), ('src/ecs/systems/coop.rs', 330, '660d0c902630cdb1eb486ce7dc30246d0d3ee43a25baef65be957439bbfbeda1')),
        'terminal_line_sha': '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c',
    },
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_coop_boss_environment::{closure#1}', 454, 24, False, 'borrow', '~structures.health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.move.env',
        'owner': 'kernel.structures',
        'role': 'st@now',
        'field': 'StructureTable.health[].current',
        'direction': 'R',
        'guard': 'other Boss passed alive at :444; poison after that may kill it without a recheck here. Pestilence >0 then any visits altar-kind slots, current read even when false, before distance; stops at first qualifying overlap',
        'epoch': 'post-Movement incl Age and after earlier possible poison handling in this other-Boss branch, before MovementDone',
        'slot': 'same enumerate structure slot selected by kind, read health then same-slot position',
        'excluded': 'no primary Boss, dead/skip Boss, later rows after short circuit, or P7 grant',
        'edges': ('post', 'env', 'env_iter'),
        'anchors': (('src/ecs/systems/coop.rs', 422, '0fa7833c7d7cb0587d7f3344a2ab26cf33a127f8d61f07466fe07362d6abe4f0'), ('src/ecs/systems/coop.rs', 423, 'd2e35de54220a5db80877a37a7375aa04622cc3991d19b7cfc93ad54b900f4de'), ('src/ecs/systems/coop.rs', 443, '8c0dde43e6cb17cad0d120f5073def755965215cb4b5a5a269785782a32a638d'), ('src/ecs/systems/coop.rs', 444, '8269f91fbc833b4843b9b24650ce1d10d784a92d3daa5abd9c1061e0b7d30715'), ('src/ecs/systems/coop.rs', 450, '3ccca40ef6ecf8071faf53bced15deb16001746c961d188343c919d78bd1ae1b'), ('src/ecs/systems/coop.rs', 451, '64918d6a216e4c3a3ab3638eff470c62ac1b0daf661ae0b65da0d3dc3759a3fd'), ('src/ecs/systems/coop.rs', 452, '6d323b62fb743945104dd1ad18b2cea343508589b583d99ca043c4cf357c4921'), ('src/ecs/systems/coop.rs', 453, '7ac95f87a61ba6c59debd1a650a7fd82ae6f65cfa390580e0592b4ac08994a6d'), ('src/ecs/systems/coop.rs', 454, '0de7ffde20a561f9701cbae71afa8b41548317079a1457d13ccd991c98e9ba07'), ('src/ecs/systems/coop.rs', 455, '9558fb8b545c1fa367d7b33217f214e182bdac4503d13c63187afcf259e1e130'), ('src/ecs/systems/coop.rs', 447, 'f6920f1c06a78148111d9a8fadef1896ad9ac738bd10bf75b9a9415373036246')),
        'terminal_line_sha': '0de7ffde20a561f9701cbae71afa8b41548317079a1457d13ccd991c98e9ba07',
    },
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 113, 22, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P7.skills.meditation',
        'owner': 'kernel.boss.roster',
        'role': 'authority.boss.hp',
        'field': 'BossTable.boss_health[].current',
        'direction': 'R',
        'guard': "caller :329 is live-selected actor; inside another i's positive/still/live mycelium branch, after i has been healed, evaluate this actor's health first before distance",
        'epoch': 'same current called actor amidst serial Meditation; i-side effect already happened; no earlier HP reread equivalence assumed',
        'slot': 'explicit [actor], distinct from i and j',
        'excluded': 'no :75/:105/:118 other-row clearance, distance, heal or P1 extrapolation',
        'edges': ('skills', 'med', 'med_other'),
        'anchors': (('src/ecs/systems/coop.rs', 329, '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c'), ('src/ecs/systems/coop.rs', 330, '660d0c902630cdb1eb486ce7dc30246d0d3ee43a25baef65be957439bbfbeda1'), ('src/ecs/systems/meditation.rs', 99, '2f8ee0c9cc0ec48fedf5cfde14dcd241d9ffbe67449e6b607d8952260b4565bd'), ('src/ecs/systems/meditation.rs', 105, 'b3b35d8fe5f78f4163e9c7403e6f191d9e1ddc87c8340657da7d15aa3b8cac8f'), ('src/ecs/systems/meditation.rs', 108, 'e5ef1807bac135436b7817bdfd30b9ac40d43935f0637ffc5246b873db72b372'), ('src/ecs/systems/meditation.rs', 113, '9cb12eb8ae3743e55ac069282909d3f2b50ffc8e258d53851246dccf94108d23'), ('src/ecs/systems/meditation.rs', 114, '1159def3a085b40da2e60fe0f1e4e9e9ef706c8a0be218340a463827ceffd25b')),
        'terminal_line_sha': '9cb12eb8ae3743e55ac069282909d3f2b50ffc8e258d53851246dccf94108d23',
    },
    ('anti_vs_sim', 'src/ecs/systems/movement.rs', 'ecs::systems::movement::update_movement_with_presentation', 165, 36, False, 'borrow', 'bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.move.snapshot',
        'owner': 'kernel.boss.roster',
        'role': 'bh@now',
        'field': 'BossTable.boss_health[].current',
        'direction': 'R',
        'guard': 'ordinary Movement entry copies primary current existence flag even when false before the alive-others list',
        'epoch': 'post-Skills, before Movement row changes',
        'slot': 'index 0 Health column, not the live-others slice',
        'excluded': 'no P7.movement.pre_snapshot grant: that catalogued phase lacks kernel.boss.roster ownership',
        'edges': ('post', 'move'),
        'anchors': (('src/ecs/systems/tick.rs', 150, 'b47da371144b9432b03a067f46107d4b23edd0c3af1df7eb21eea4ebc96dc890'), ('src/ecs/systems/tick.rs', 154, 'd6bbedad84aac10d98d14b006ea74ef2558b1c77ae78dcb1564124f2e0d01c8e'), ('src/ecs/systems/coop.rs', 422, '0fa7833c7d7cb0587d7f3344a2ab26cf33a127f8d61f07466fe07362d6abe4f0'), ('src/ecs/systems/movement.rs', 163, '53df842e7b5a5da6e705451096ebac15d1c21f6c6aa588c00fb21bb7cb6221ee'), ('src/ecs/systems/movement.rs', 165, 'd9423af9dc3f92a263a23b03eb16c7616d069724556cd321a03198c3393f4d0d'), ('src/ecs/systems/movement.rs', 168, 'b48abfbcafba064932e17bc7e32bac56e3ef342bc2367d57da3fef17ba911764')),
        'terminal_line_sha': 'd9423af9dc3f92a263a23b03eb16c7616d069724556cd321a03198c3393f4d0d',
    },
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_black_holes_with_presentation', 1991, 16, False, 'borrow', '~bosses[].boss_health', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.skills.holes',
        'owner': 'kernel.boss.roster',
        'role': 'bh@now',
        'field': 'BossTable.boss_health[].current',
        'direction': 'R',
        'guard': 'only for drained hole damage events and each Boss visited before distance/pull checks; no event means no read',
        'epoch': 'current ordered per-event rows after Soul Link and before heroes, past events may have affected health',
        'slot': 'lockstep BossTable::iter_mut; current read despite mutable carrier; before any damage for that occurrence',
        'excluded': 'no damage/position/timer writes',
        'edges': ('skills', 'holes', 'holes_iter'),
        'anchors': (('src/ecs/systems/coop.rs', 338, 'debe2a517b3ded53585babe585ad2e8c6bdc90e91e92ba256aea210ddf76a8a9'), ('src/ecs/systems/coop.rs', 339, '866da0b5f7dc942f2902a21dd10935739379c0f32010240643aaea66b18fea2d'), ('src/ecs/systems/coop.rs', 340, '076a3d391924520da81c327efec032040a48fc9bbed7372509442fa2d43e01e8'), ('src/ecs/systems/skills.rs', 1984, 'fe3f0d89c40a61a606b54f1492a296e142c1c28be31eb6007c89b291a9a4a166'), ('src/ecs/systems/skills.rs', 1986, 'abc783ad546c64bfbf7cb31193a494a2778639b67952015806190e6c4da9e975'), ('src/ecs/systems/skills.rs', 1990, 'b5a13efdf374064ed5c2c2d245ad32dd9b945e67ed622461b912e27fb0649297'), ('src/ecs/systems/skills.rs', 1991, 'e4ce185ddb6cb095e49b0a1b48c10e510cea7c42f56b6b8dd8874886227be4ed'), ('src/ecs/systems/skills.rs', 1992, '553872b18519a9074803bf99b487ea8920affb724d799c9a5e96f9a5de94aa6a')),
        'terminal_line_sha': 'e4ce185ddb6cb095e49b0a1b48c10e510cea7c42f56b6b8dd8874886227be4ed',
    },
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_enemy_mob_attacks_with_presentation::{closure#1}', 1679, 26, False, 'borrow', '~bosses.boss_health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.skills.ranged',
        'owner': 'kernel.boss.roster',
        'role': 'bh@now',
        'field': 'BossTable.boss_health[].current',
        'direction': 'R',
        'guard': 'visited admitted ranged tier, the attacking Mob passed alive and cooldown gates; Some target ID resolves in BossTable, Option::filter runs only for returned i',
        'epoch': 'current after complete Boss loop, before later ordered generated shots, on immutable BossTable alias',
        'slot': 'assigned ID search returns packed i from BossTable.id; same i indexes Health with no mutation between; fallback is distinct',
        'excluded': 'no invalid ID, nearest fallback at :1681, mob health guard, cooldown/shot mutation, or P7 authority.boss.hp assumption',
        'edges': ('skills', 'ranged', 'assigned_id'),
        'anchors': (('src/ecs/systems/coop.rs', 337, '222bb24da734e0b2245b1cf9abd9285d2fe71c20cf99f52c56454c5e1c10ea78'), ('src/ecs/systems/skills.rs', 1659, 'fde7ef900dcee29c8d98af7cdee7ba34f0ae454f7a73d17e410143730851bfa3'), ('src/ecs/systems/skills.rs', 1664, 'a15d0881c5e89326ea4c2d98ad05d294f340387871d3131fa284e5dd36300a39'), ('src/ecs/systems/skills.rs', 1665, 'ab77cb83594dc1c94d31d5e3ee48bad3808e683b3532953e69791bb1f11cbf91'), ('src/ecs/systems/skills.rs', 1668, '27f43697e9c4c4da2daae2ce2da42c4e47f651dfd3871f08bca6bbab75b995a1'), ('src/ecs/systems/skills.rs', 1673, '5938773b23ea6a30d9c62fa1b0c88d95737b2676f3d12fb403be8e441cc9871c'), ('src/ecs/systems/skills.rs', 1678, 'ec3886ff0babcb703add03d810f1bbd82cb8ec8ad2cc8340903f665685e1f192'), ('src/ecs/systems/skills.rs', 1679, '61fc0e9ba9b1493066e649c4ed94f2693ec89e96035e778aae8fd79477070098'), ('src/ecs/systems/skills.rs', 1680, '4afe35dfcf12ccc79ce8d492dac5805e2199f3fd6ceb2457fc9dd7b5fbcc90c7'), ('src/ecs/bosses.rs', 74, 'a004c021d806ac2bb8db264b1e29d8b11b7ced8d4f2c8b8a5d4e62b888647678')),
        'terminal_line_sha': '61fc0e9ba9b1493066e649c4ed94f2693ec89e96035e778aae8fd79477070098',
    },
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2343, 16, False, 'borrow', '~mobs[].health', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.skills.heroes',
        'owner': 'kernel.mob.health-status-resistance',
        'role': 'mh@now',
        'field': 'MobTable.visible.health[].current',
        'direction': 'R',
        'guard': 'drain one staged hero heal, match exact ID in current visible id slots, check Health current even if dead; absent id skips',
        'epoch': 'late ordered shared Skills, after staged actions and local appends, before heal for this staged item',
        'slot': 'position in current visible IDs used immediately by row_mut; MobMut.health aliases same visible.health[slot]',
        'excluded': 'P7.hero_clone lacks health dataset reciprocal even if role text mentions id_hp; no write/heal or extra mob guard',
        'edges': ('skills', 'heroes', 'mob_visible', 'mob_row'),
        'anchors': (('src/ecs/systems/coop.rs', 339, '866da0b5f7dc942f2902a21dd10935739379c0f32010240643aaea66b18fea2d'), ('src/ecs/systems/coop.rs', 340, '076a3d391924520da81c327efec032040a48fc9bbed7372509442fa2d43e01e8'), ('src/ecs/systems/skills.rs', 2340, 'bfd8178ea3de89519c7a9d5358dc3c01314b942af361732e661627f7b0b98dec'), ('src/ecs/systems/skills.rs', 2341, '5062e19dbf0a38f32c25d9b131292cd36b680d29c2b7a0dfe201abc62d218735'), ('src/ecs/systems/skills.rs', 2342, 'cd4288d83616b7789dca766688043b826da84e6299cb5ce184c179abbfa84859'), ('src/ecs/systems/skills.rs', 2343, 'cee7541a1ba41ebaf690ce4ff860f4e7fd920ecfb9ae0ce4e641d31297b1a917'), ('src/ecs/systems/skills.rs', 2344, 'ab4028803c969cec12d15b5fa3de01dca8d1b6413f0b6de99d7e169114b12b1f'), ('src/ecs/mobs.rs', 144, 'ef558f47b1597be6f6a305d6a5010402fc2de920b81152c1eeab2a65efcfa227'), ('src/ecs/mobs.rs', 404, 'bdf7b2cc608e1e7f84a9579782b99d7dc904a7da7e80c551318c39c7f508757e'), ('src/ecs/mobs.rs', 505, 'f691ca5713ed6b16d7dfcfba263ddd9b0302b4aa477251ca10e43e37c76d68cd'), ('src/ecs/mobs.rs', 510, 'cc4f6c2b6d0d81e5f6c586f61e7fffa75c318cba0251968d7f1d7df9b6ede2e2')),
        'terminal_line_sha': 'cee7541a1ba41ebaf690ce4ff860f4e7fd920ecfb9ae0ce4e641d31297b1a917',
    },
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_world_structures_with_presentation', 1759, 79, False, 'borrow', 'structures.health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.skills.structures',
        'owner': 'kernel.structures',
        'role': 'st@now',
        'field': 'StructureTable.health[].current',
        'direction': 'R',
        'guard': 'ordinary once if actor0 exists, outside its alive branch; each ascending slot with altar kind reads current before deciding whether to enter row work',
        'epoch': 'after actor0 personal branch if taken; before later actor effects, no slot substitution',
        'slot': 'same slot as kind and subsequent row_mut; read can be false',
        'excluded': 'no timer changes, positional waves, or spawn',
        'edges': ('skills', 'struct'),
        'anchors': (('src/ecs/systems/coop.rs', 329, '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c'), ('src/ecs/systems/coop.rs', 333, '9559f1db9affa7f8202c97672baf303a41ff4c280f518675b1d336f37e90cef0'), ('src/ecs/systems/coop.rs', 334, 'a57f39eee4d6df1c045039b76ad7b6aa0daf5a0f30efaa4ea61f67f1eaf4fdae'), ('src/ecs/systems/skills.rs', 1757, '26fd83353e0ad649d7e80da108d22cadb83dcfad9f2c50df24252b8cfa7f9363'), ('src/ecs/systems/skills.rs', 1758, 'b18c79faa9c6ee0f4051a4509750547efa4ab32c13911fa011ef525706459814'), ('src/ecs/systems/skills.rs', 1759, 'babe6c880dcfec430174693d574f822fbfa8c4cce8446dfc4daa1fc4ffb9ff22'), ('src/ecs/systems/skills.rs', 1760, '83c809cc97750bfa6dee47701c9c69bd672bb8c036aaa3c6b9d20f610ab43433')),
        'terminal_line_sha': 'babe6c880dcfec430174693d574f822fbfa8c4cce8446dfc4daa1fc4ffb9ff22',
    },
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_world_structures_with_presentation', 1773, 79, False, 'borrow', 'structures.health[]', 'ecs::components::combat::Health::is_alive'): {
        'phase': 'P1.skills.structures',
        'owner': 'kernel.structures',
        'role': 'st@now',
        'field': 'StructureTable.health[].current',
        'direction': 'R',
        'guard': 'ordinary same slot iteration, earlier altar arm not taken and kind is Wall; read current before subtracting lifetime',
        'epoch': 'same current structure pass before lifetime effects and before later actors',
        'slot': 'wall slot from same structure_type iteration; separate from fresh direct current=0:1776 already reviewed',
        'excluded': 'no write/max/removal or Structure subphases',
        'edges': ('skills', 'struct'),
        'anchors': (('src/ecs/systems/coop.rs', 333, '9559f1db9affa7f8202c97672baf303a41ff4c280f518675b1d336f37e90cef0'), ('src/ecs/systems/coop.rs', 334, 'a57f39eee4d6df1c045039b76ad7b6aa0daf5a0f30efaa4ea61f67f1eaf4fdae'), ('src/ecs/systems/skills.rs', 1757, '26fd83353e0ad649d7e80da108d22cadb83dcfad9f2c50df24252b8cfa7f9363'), ('src/ecs/systems/skills.rs', 1758, 'b18c79faa9c6ee0f4051a4509750547efa4ab32c13911fa011ef525706459814'), ('src/ecs/systems/skills.rs', 1759, 'babe6c880dcfec430174693d574f822fbfa8c4cce8446dfc4daa1fc4ffb9ff22'), ('src/ecs/systems/skills.rs', 1773, '281cc5cd5f354d48ee6a649799157ca36f4f41f2dcdccf290044112d0cbb155a'), ('src/ecs/systems/skills.rs', 1774, 'c9658f7a70b076d05a2b4b569c1a5fdf2720b5fc146b06cfa52818e36efea7ef'), ('src/ecs/systems/skills.rs', 1776, 'dc4acf1b3c15fb0fe76c214ea75c0dcde27e9ccebb9ab598a7c7a26acaecab68')),
        'terminal_line_sha': '281cc5cd5f354d48ee6a649799157ca36f4f41f2dcdccf290044112d0cbb155a',
    },
}
ROW_FIELDS = {
    ('bosses.boss_health[]', 'kernel.boss.roster'): 'BossTable.boss_health[].current',
    ('structures.health[]', 'kernel.structures'): 'StructureTable.health[].current',
    ('~bosses.boss_health[]', 'kernel.boss.roster'): 'BossTable.boss_health[].current',
    ('~bosses[].boss_health', 'kernel.boss.roster'): 'BossTable.boss_health[].current',
    ('~mobs[].health', 'kernel.mob.health-status-resistance'): 'MobTable.visible.health[].current',
    ('~structures.health[]', 'kernel.structures'): 'StructureTable.health[].current',
}
EDGES = {
    'ai': (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::update_boss', 165, 65, False, 'borrow-mut', '*', 'ecs::systems::boss_ai::update_boss_ai_with_presentation'), _CFG_0),
    'ai_age': (('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::update_boss_ai_with_presentation', 27, 24, False, 'borrow-mut', '*', 'ecs::systems::boss_ai::update_boss_timers'), _CFG_0),
    'assigned_id': (('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_enemy_mob_attacks_with_presentation::{closure#0}', 1678, 57, False, 'borrow', '~bosses', 'ecs::bosses::BossTable::index_of'), _CFG_0),
    'boss_scratch': (('anti_vs_sim', 'src/ai/sensors.rs', 'ai::sensors::extract_boss_observations::{closure#0}', 123, 104, False, 'borrow', '*', 'ai::sensors::extract_boss_observations_with_scratch'), _CFG_0),
    'boss_sensor': (('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::update_boss_ai_with_presentation', 44, 73, False, 'borrow', '*', 'ai::sensors::extract_boss_observations'), _CFG_0),
    'dir_row': (('anti_vs_sim', 'src/ai/sensors.rs', 'ai::sensors::extract_director_observations', 1152, 25, False, 'borrow', 'bosses', 'ecs::bosses::BossTable::row'), _CFG_0),
    'dir_sensor': (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_director_decision', 278, 65, False, 'borrow', '*', 'ai::sensors::extract_director_observations'), _CFG_0),
    'env': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_post_effects_tick_inner', 423, 34, False, 'borrow-mut', '*', 'ecs::systems::coop::update_coop_boss_environment'), _CFG_0),
    'env_iter': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_coop_boss_environment', 452, 35, False, 'borrow', '~structures.structure_type', 'core::slice::<impl [T]>::iter'), _CFG_0),
    'heroes': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 340, 91, False, 'borrow-mut', '*', 'ecs::systems::skills::update_heroes_and_clones_with_presentation'), _CFG_0),
    'holes': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 339, 85, False, 'borrow-mut', '*', 'ecs::systems::skills::update_black_holes_with_presentation'), _CFG_0),
    'holes_iter': (('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_black_holes_with_presentation', 1990, 33, False, 'borrow-mut', 'bosses', 'ecs::bosses::BossTable::iter_mut'), _CFG_0),
    'human': (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::update_boss', 163, 69, False, 'borrow-mut', '*', 'ecs::systems::boss_ai::update_player_boss_with_presentation'), _CFG_0),
    'human_age': (('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::update_player_boss_with_presentation', 132, 24, False, 'borrow-mut', '*', 'ecs::systems::boss_ai::update_boss_timers'), _CFG_0),
    'human_dash': (('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::update_player_boss_with_presentation', 150, 59, False, 'borrow-mut', '*', 'ecs::systems::boss_ai::resolve_boss_dash_with_presentation'), _CFG_0),
    'med': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 330, 96, False, 'borrow-mut', '*', 'ecs::systems::meditation::update_meditation_with_presentation'), _CFG_0),
    'med_other': (('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 99, 20, False, 'borrow', 'bosses', 'ecs::bosses::BossTable::other_indices'), _CFG_0),
    'mob_row': (('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2342, 30, False, 'borrow-mut', 'mobs', 'ecs::mobs::MobTable::row_mut'), _CFG_0),
    'mob_visible': (('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2341, 35, False, 'borrow', 'mobs', 'ecs::mobs::MobTable::visible'), _CFG_0),
    'move': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_post_effects_tick_inner', 422, 84, False, 'borrow-mut', '*', 'ecs::systems::movement::update_movement_with_presentation'), _CFG_0),
    'post': (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 154, 56, False, 'borrow-mut', '*', 'ecs::systems::coop::update_post_effects_tick_inner'), _CFG_0),
    'ranged': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 337, 91, False, 'borrow-mut', '*', 'ecs::systems::skills::update_enemy_mob_attacks_with_presentation'), _CFG_0),
    'skills': (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 150, 67, False, 'borrow-mut', '*', 'ecs::systems::coop::update_all_boss_effects_with_presentation'), _CFG_0),
    'struct': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 334, 98, False, 'borrow-mut', '*', 'ecs::systems::skills::update_world_structures_with_presentation'), _CFG_0),
    'tick_boss': (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 138, 48, False, 'borrow-mut', '*', 'ecs::systems::tick::update_boss'), _CFG_0),
}
PHASE_PINS = {
    'P1.dec.ai': {
        'reads': ['bh@now', 'bp@now', 'bt@now', 'bi@now', 'bai@now', 'rules@now', 'model@now', 'grid@retained', 'mv@now', 'g@now', 'bdt@now'],
        'writes': ['bp@now', 'bt@now', 'bi@now', 'bai@now', 'sensor@scratch', 'mh@now', 'mv@now', 'st@now', 'pr@now', 'id@now', 'sink@view'],
        'resources': ['ai.sensor.numeric_vectors', 'ai.weights', 'kernel.boss.inventory', 'kernel.boss.roster', 'kernel.core.time-and-random', 'kernel.gems', 'kernel.mob.health-status-resistance', 'kernel.mobs', 'kernel.projectiles', 'kernel.spatial-grid', 'kernel.structures', 'kernel.world.identity-and-contributors', 'view.effects.workset'],
        'source_refs': ['src/ecs/systems/tick.rs:165', 'src/ecs/systems/boss_ai.rs:26', 'src/ecs/systems/boss_ai.rs:28', 'src/ecs/systems/boss_ai.rs:39', 'src/ecs/systems/boss_ai.rs:41', 'src/ecs/systems/boss_ai.rs:44', 'src/ai/sensors.rs:120', 'src/ai/sensors.rs:353'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'otherwise cached model cadence or heuristic, earlier slots visible',
        'order': 'same ordered actor pass',
        'cfg': 'ai_branch',
    },
    'P1.dec.player': {
        'reads': ['bh@now', 'bp@now', 'bt@now', 'bi@now', 'bin@now', 'grid@retained', 'mi@now', 'mh@now', 'mv@now', 'st@now', 'pr@now'],
        'writes': ['bp@now', 'bt@now', 'bi@now', 'mh@now', 'mv@now', 'st@now', 'pr@now', 'id@now', 'sink@view'],
        'resources': ['kernel.boss.inventory', 'kernel.boss.roster', 'kernel.mob.health-status-resistance', 'kernel.mobs', 'kernel.projectiles', 'kernel.spatial-grid', 'kernel.structures', 'kernel.world.identity-and-contributors', 'view.effects.workset'],
        'source_refs': ['src/ecs/systems/tick.rs:163'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'selected human path, common timers/alive gate and direct dash',
        'order': 'ordered by Boss packed slot, live current HP; old grid candidate validity not inferred',
        'cfg': 'player_branch',
    },
    'P1.move.env': {
        'reads': ['bid@now', 'bh@after_move', 'bp@after_move', 'bt@after_move', 'st@now', 'dp@now', 'bi@after_move', 'total@after_move'],
        'writes': ['bh@after_move', 'bp@after_move', 'bt@after_move', 'bi@after_move', 'total@after_move', 'bdt@after_move'],
        'resources': ['kernel.boss.inventory', 'kernel.boss.roster', 'kernel.director', 'kernel.structures', 'kernel.world.identity-and-contributors'],
        'source_refs': ['src/ecs/systems/coop.rs:423', 'src/ecs/systems/coop.rs:443', 'src/ecs/systems/coop.rs:447', 'src/ecs/systems/coop.rs:452', 'src/ecs/systems/coop.rs:459', 'src/ecs/systems/coop.rs:462', 'src/ecs/systems/coop.rs:463', 'src/ecs/systems/coop.rs:444', 'src/ecs/systems/coop.rs:445', 'src/ecs/systems/coop.rs:451', 'src/ecs/systems/coop.rs:457', 'src/ecs/bosses.rs:150', 'src/ecs/bosses.rs:151', 'src/ecs/bosses.rs:155', 'src/ecs/bosses.rs:130', 'src/ecs/bosses.rs:137', 'src/ecs/bosses.rs:138', 'src/ecs/bosses.rs:144', 'src/ecs/bosses.rs:142', 'src/ecs/bosses.rs:145', 'src/ecs/world.rs:457'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'live other slots excluding primary, typed live altar/kind/HP/pos and walls Pos/Radius',
        'order': 'after Movement incl Age, before barrier',
        'cfg': 'stock_and_diagnostic',
    },
    'P1.move.snapshot': {
        'reads': ['bid@now', 'bh@now', 'bp@now', 'mv@now'],
        'writes': ['prior@before_move', 'crowd@before_move', 'grid@before_move'],
        'resources': ['kernel.boss.roster', 'kernel.crowd-grid', 'kernel.mobs', 'kernel.spatial-grid', 'kernel.world.tick-scratch'],
        'source_refs': ['src/ecs/systems/movement.rs:168', 'src/ecs/systems/movement.rs:176', 'src/ecs/systems/movement.rs:177', 'src/ecs/systems/movement.rs:178', 'src/ecs/systems/movement.rs:179', 'src/ecs/systems/movement.rs:185'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'primary copy and fixed alive-others list; retained Mob slots copied before movement',
        'order': 'after Skills; before any Movement row changes',
        'cfg': 'stock_and_diagnostic',
    },
    'P1.skills.heroes': {
        'reads': ['mi@now', 'mh@now', 'bid@now', 'bp@now', 'g@now', 'id@now'],
        'writes': ['mi@now', 'mv@now', 'mh@now', 'pr@now', 'rng@active', 'sink@view', 'pools@now', 'st@now', 'g@now', 'id@now'],
        'resources': ['kernel.boss.roster', 'kernel.core.time-and-random', 'kernel.gems', 'kernel.mob.health-status-resistance', 'kernel.mobs', 'kernel.pools-and-holes', 'kernel.projectiles', 'kernel.structures', 'kernel.world.identity-and-contributors', 'view.effects.workset'],
        'source_refs': ['src/ecs/systems/coop.rs:340', 'src/ecs/systems/skills.rs:2284'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'hero/clone owner selectors',
        'order': 'last shared Skills pass',
        'cfg': 'stock_and_diagnostic',
    },
    'P1.skills.holes': {
        'reads': ['pools@now', 'mi@now', 'mv@now', 'mh@now', 'bid@now', 'bp@now', 'bh@now'],
        'writes': ['pools@now', 'bp@now', 'bh@now', 'bt@now', 'bi@now', 'total@now', 'ss@scratch', 'sink@view', 'bdt@now'],
        'resources': ['kernel.boss.inventory', 'kernel.boss.roster', 'kernel.mob.health-status-resistance', 'kernel.mobs', 'kernel.pools-and-holes', 'kernel.skills.scratch', 'kernel.world.identity-and-contributors', 'view.effects.workset'],
        'source_refs': ['src/ecs/systems/coop.rs:339', 'src/ecs/systems/skills.rs:1952', 'src/ecs/systems/skills.rs:1990', 'src/ecs/systems/skills.rs:1991', 'src/ecs/systems/skills.rs:1997', 'src/ecs/systems/skills.rs:2001', 'src/ecs/bosses.rs:130', 'src/ecs/bosses.rs:137', 'src/ecs/bosses.rs:138', 'src/ecs/bosses.rs:144'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'selected hole reads current living owner by Mob ID/HP/position; ordered local hole damage-event workset then selected current role pose/HP',
        'order': 'after Soul Link before heroes',
        'cfg': 'stock_and_diagnostic',
    },
    'P1.skills.meditate': {
        'reads': ['bh@now', 'bp@now', 'bi@now', 'bdt@now'],
        'writes': ['bh@now', 'bp@now', 'bi@now', 'sink@view', 'bdt@now'],
        'resources': ['kernel.boss.inventory', 'kernel.boss.roster', 'view.effects.workset'],
        'source_refs': ['src/ecs/systems/coop.rs:330', 'src/ecs/systems/coop.rs:319', 'src/ecs/systems/coop.rs:320', 'src/ecs/systems/coop.rs:329', 'src/ecs/systems/meditation.rs:10', 'src/ecs/systems/meditation.rs:15', 'src/ecs/systems/meditation.rs:16', 'src/ecs/systems/meditation.rs:24'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'live current Boss',
        'order': 'after ray before personal Skills',
        'cfg': 'stock_and_diagnostic',
    },
    'P1.skills.ranged': {
        'reads': ['mi@now', 'mh@now', 'mv@now', 'bh@now', 'bp@now'],
        'writes': ['mv@now', 'pr@now', 'sink@view'],
        'resources': ['kernel.boss.roster', 'kernel.mob.health-status-resistance', 'kernel.mobs', 'kernel.projectiles', 'view.effects.workset'],
        'source_refs': ['src/ecs/systems/coop.rs:337'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'narrow current tier/HP/timer/distance',
        'order': 'after complete Boss loop',
        'cfg': 'stock_and_diagnostic',
    },
    'P1.skills.structures': {
        'reads': ['st@now', 'dp@now', 'clock@now', 'bid@now', 'dspawn@now', 'id@now'],
        'writes': ['st@now', 'mi@now', 'mv@now', 'mh@now', 'pr@now', 'rng@active', 'sink@view', 'dspawn@now', 'id@now'],
        'resources': ['kernel.boss.roster', 'kernel.core.time-and-random', 'kernel.director', 'kernel.mob.health-status-resistance', 'kernel.mobs', 'kernel.projectiles', 'kernel.structures', 'kernel.world.identity-and-contributors', 'view.effects.workset'],
        'source_refs': ['src/content/mobs.rs:526', 'src/ecs/systems/coop.rs:334', 'src/ecs/systems/skills.rs:1859', 'src/ecs/systems/skills.rs:1913', 'src/ecs/systems/skills.rs:1923'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'once for actor0 regardless HP after personal branch',
        'order': 'before actor1 effects, before post-move grid rebuild',
        'cfg': 'stock_and_diagnostic',
    },
    'P6.AI1.boss_structure_scratch': {
        'reads': ['world.structure.pos', 'world.structure.kind', 'world.structure.health', 'world.structure.active', 'world.structure.state_timer', 'world.boss.actor'],
        'writes': ['sensors.boss_structure_tls'],
        'resources': ['ai.sensor.structure_work', 'kernel.structures'],
        'source_refs': ['src/ai/sensors.rs:32', 'src/ai/sensors.rs:435', 'src/ai/sensors.rs:437', 'src/ai/sensors.rs:450', 'src/ai/sensors.rs:460', 'src/ai/sensors.rs:465', 'src/ai/sensors.rs:466'],
        'source_epoch': 'current entity columns, retained owner capacity only from previous calls',
        'query': 'clear two typed projected working sets; collect every qualifying living altar and all obelisks; first active chosen in source order before nearest sorts.',
        'order': 'two unstable by-distance sorts; do not promise stable tie order; source ordering for mean separately preserved.',
        'cfg': 'common sim ordinary prior Director/previous actor decisions -> current selected living AI Boss slot; human routes separate',
    },
    'P6.AI1.director_focus': {
        'reads': ['world.boss.roster', 'world.boss.primary', 'world.clock', 'world.boss.inventory'],
        'writes': ['director.obs.focus', 'director.obs.actor'],
        'resources': ['ai.sensor.numeric_vectors', 'kernel.boss.inventory', 'kernel.boss.roster'],
        'source_refs': ['src/ai/sensors.rs:1148', 'src/ai/sensors.rs:1151', 'src/ai/sensors.rs:1152', 'src/ai/sensors.rs:1162', 'src/ai/sensors.rs:1163', 'src/ai/sensors.rs:1164', 'src/ai/sensors.rs:1208'],
        'source_epoch': 'current living focus obtained from primary/others, and explicit primary-only lanes',
        'query': 'choose living primary or first living other, else default current primary; do not substitute focus for explicitly primary-only lanes.',
        'order': 'fixed initial role tensor slots; order holds even multi-Boss.',
        'cfg': 'common sim crate ordinary authority callback, app/headless when selected; diagnostic sensor ablation optional distinct',
    },
    'P7.skills.meditation': {
        'reads': ['authority.boss.hp', 'authority.boss.inventory', 'authority.boss.skills', 'authority.boss.motion'],
        'writes': ['authority.boss.hp', 'authority.boss.inventory', 'authority.boss.skills', 'authority.effects'],
        'resources': ['kernel.boss.inventory', 'kernel.boss.roster', 'view.effects.workset'],
        'source_refs': ['src/ecs/systems/coop.rs:329', 'src/ecs/systems/coop.rs:330', 'src/ecs/systems/coop.rs:331'],
        'source_epoch': 'current actor, live-only after pending/ray',
        'query': 'canonical living actor meditation updates own timers/buffs and current eligibility used by personal skills.',
        'order': 'meditation before personal skill reads; no concurrent actor write to shared World.',
        'cfg': 'ordinary authority shared sim crate, no external/codec branch',
    },
}
ROOT_OWNER = {
    'bosses': 'kernel.boss.roster',
    'mobs': 'kernel.mobs',
    'structures': 'kernel.structures',
}
RES_TYPES = {
    'bh': 'boss_health:Health(current/max:f32)/Resistances',
    'mh': 'Health/StatusEffects/Resistances/last_hit_boss_id:Option<u8>',
    'st': 'id:usize/pos:Vec2/radius:f32/kind:u8/Health/active:bool+timers',
}
EDGE_LOOKUP = {(s[0], s[1], s[3], s[4], s[8]): (s, profiles) for s, profiles in EDGES.values()}
from hashlib import sha256
import csv
from io import StringIO
import json

KIND="health_alive_group"
NAME="world-health-alive-group.tsv"
SIM="anti_vs_sim"
APP="Anti_VS"
WIN="x86_64-pc-windows-msvc"
GNU="x86_64-unknown-linux-gnu"
CALLEE="ecs::components::combat::Health::is_alive"
ALL=frozenset(f"{case}{i:02}" for case in ("N","n") for i in range(64))
WIN_COMPILER_RAW="48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4"
HEALTH_LF="c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2"
HFILE="src/ecs/components/combat.rs"

def need(x,why):
 if not x:
  raise ValueError(why)
def h(raw):
 return sha256(raw).hexdigest()
def src(root):
 return {n:(root/n).read_bytes() for n in PIN}
def typed(s):
 return tuple(getattr(s,n) for n in ("target","file","body","line","column","expanded","mode","place","call"))
def units_check(units,tags):
 triples={u["key"]["triple"] for u in units}
 need(len(triples)==1 and triples<={WIN,GNU} and tags.get("dev-stock-000")=="N00", "unsupported native target/profile")
 triple=next(iter(triples))
 for target,kind,features in ((APP,"bin",["default","iroh-net"]),(SIM,"lib",[])):
  got=[u for u in units if u["profile"]=="dev-stock-000" and u["key"]["target"]==target and not u["key"]["test"]]
  want={"triple":triple,"package":target,"target":target,"kind":kind,"features":features,"test":False,"debug_assertions":True}
  need(len(got)==1 and got[0]["key"]==want,"unsupported or duplicate stock native APP/SIM unit")
def exact_sources(blobs,proposal):
 need(set(blobs)==set(PIN) and PIN[HFILE]==(WIN_COMPILER_RAW,HEALTH_LF),"exact current source set")
 text={}
 for n,(raw_sha,lf_sha) in PIN.items():
  raw=blobs[n]; lf=raw.replace(b"\r\n",b"\n")
  need(h(raw) in {raw_sha,lf_sha} and b"\r" not in lf and h(lf)==lf_sha,"stale raw/LF source "+n)
  text[n]=lf.decode("utf-8").splitlines()
 a=text[HFILE]
 need([l.strip() for l in a[30:33]]==["pub fn is_alive(&self) -> bool {","self.current > 0.0","}"] and a[21].strip()=="pub current: f32,","not pure Health.current read")
 for k,record in proposal.items():
  need(h(text[k[1]][k[3]-1].encode())==record["terminal_line_sha"],"terminal source no longer bound")
  for file,line,pin in record["anchors"]:
   need(h(text[file][line-1].encode())==pin,"stale exact epoch/row/guard source "+file+":"+str(line))
 return text
def registry_check(registry,phases,resources,owners,data,proposal):
 rp={r["id"]:r for r in registry["systems"]}
 ds={r["dataset"]:r["systems"] for r in registry["dataset_system_join"]}
 d={r["id"] for r in data["datasets"]}
 need(len(rp)==len(registry["systems"]) and len(ds)==len(registry["dataset_system_join"]) and len(d)==len(data["datasets"]),"ambiguous forward/reverse registry")
 for root,res,dataset in (("bosses","bh","kernel.boss.roster"),("structures","st","kernel.structures"),("mobs","mh","kernel.mob.health-status-resistance")):
  need(owners.get(root)==ROOT_OWNER[root] and resources.get(res,{}).get("dataset")==dataset and resources[res]["type"]==RES_TYPES[res],"wrong exact physical root/dataset schema")
 for k,row in proposal.items():
  phase,owner,role=row["phase"],row["owner"],row["role"]
  try: record=rp[phase]
  except KeyError: raise ValueError("missing exact phase issuer")
  need(phase in phases and record==phases[phase] and owner in d and record["resources"].count(owner)==1 and ds.get(owner,[]).count(phase)==1,
       "missing reciprocal precise issuer dataset")
  need(record["reads"].count(role)==1,"no explicit existing terminal read role")
  need({field:record[field] for field in PHASE_PINS[phase]}==PHASE_PINS[phase],"selected phase/epoch/caller changed")
  need((row["direction"],row["field"])==("R",ROW_FIELDS[(k[7],owner)]),"only selected Health.current read")
def expected():
 return {k:{(r["phase"],r["owner"])} for k,r in PROPOSAL.items()}
def require_binding(s,pairs,tags):
 k=typed(s)
 need(k in PROPOSAL and pairs==expected()[k] and set(tags)==ALL,"non-exact HealthAlive current read/phase")
def classify(sites):
 observed={}
 for s,tags in sites.items():
  k=typed(s); cap=CALLEE if k[0]==SIM else "anti_vs_sim::"+CALLEE if k[0]==APP else None
  if cap is not None and k[8]==cap and k[6] in ("borrow","borrow-mut") and any(x.startswith("N") for x in tags):
   need(k not in observed,"duplicate treated HealthAlive typed key")
   observed[k]=s
 need(set(observed)==set(BOUNDARY) and len(observed)==36,"not the exact 36 typed receiver/owner/column keys")
 lines=[]
 for k,s in observed.items():
  tags=sorted(sites[s]); need(tuple(tags)==BOUNDARY[k][1],"exact paired profile membership altered")
  lines.append("\t".join([*map(str,k),",".join(tags)])+"\n")
 need(h("".join(sorted(lines)).encode())==KEYS_SHA,"paired 36-profile anti-join hash")
 return observed
def exact_edges(sites,proposal):
 bypos={}
 for s,v in sites.items():
  k=typed(s)
  token=(k[0],k[1],k[3],k[4],k[8])
  if token in EDGE_LOOKUP:
   need(token not in bypos and k==EDGE_LOOKUP[token][0] and tuple(sorted(v))==EDGE_LOOKUP[token][1],
        "missing precise typed caller/alias parent and profiles")
   bypos[token]=k
 need(set(bypos)==set(EDGE_LOOKUP),"missing precise typed caller/alias parent and profiles")
 for row in proposal.values():
  need(all(id in EDGES for id in row["edges"]),"unknown exact route")
def prior_and_fresh(observed,pending,upstream,previous,proposal):
 seen={s for group in previous.values() for s in group}
 for k,s in observed.items():
  state,_,prior=BOUNDARY[k]
  links=tuple(upstream.get(s,()))
  if state=="ALREADY_WITNESSED":
   for kind,phase,owner in prior:
    if kind=="anchors":
     need(links==(phase,),"prior Movement anchor no longer exact")
    else:
     need(previous.get(kind,{}).get(s) is not None and (phase,owner) in previous[kind][s],"prior witnessed Health/Revives scope drift")
   seen_prev={(tag,p,d) for tag,group in previous.items() for p,d in group.get(s,())}
   need(seen_prev=={t for t in prior if t[0]!="anchors"} and (any(t[0]=="anchors" for t in prior) or not links),"overlapping previously admitted scope")
  else:
   need(not links and s not in seen and pending.get(s)=="borrow","old/unreviewed receiver not untouched borrow")
   need((k in proposal)==(state=="READY_SCOPED_REVIEW"),"cannot recredit or promote hold/diagnostic receiver")
def render():
 o=StringIO(newline="")
 w=csv.writer(o,delimiter="\t",lineterminator="\n")
 w.writerow(("target","source","body","line","column","expanded","mode","receiver_place","callee","phase","owner","read_role","access",
             "physical_current","guard","epoch","row","excluded_paths","typed_edge_names","source_line_sha256"))
 for k,r in sorted(PROPOSAL.items()):
  w.writerow((*k,r["phase"],r["owner"],r["role"],r["direction"],r["field"],r["guard"],r["epoch"],r["slot"],r["excluded"],",".join(r["edges"]),r["terminal_line_sha"]))
 return o.getvalue()
def resolve(*,sites,pending,units,tags,blobs,registry,phases,resources,owners,data,linked,previous):
 units_check(units,tags)
 exact_sources(blobs,PROPOSAL)
 registry_check(registry,phases,resources,owners,data,PROPOSAL)
 observed=classify(sites)
 exact_edges(sites,PROPOSAL)
 prior_and_fresh(observed,pending,linked,previous,PROPOSAL)
 allowed=expected()
 out={observed[k]:p for k,p in allowed.items()}
 for s,p in out.items():require_binding(s,p,sites[s])
 need(len(out)==15,"cannot infer other HealthAlive entries")
 return render(),out
