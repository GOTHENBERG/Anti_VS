"""Exact ordinary P1 Health::heal terminal on seven selected current rows only.
Verified paired HealthHeal23 dossier 182a938e; accepted original post-App tree 0536103f.
"""
_CFG_0 = tuple('N00,N01,N02,N03,N04,N05,N06,N07,N08,N09,N10,N11,N12,N13,N14,N15,N16,N17,N18,N19,N20,N21,N22,N23,N24,N25,N26,N27,N28,N29,N30,N31,N32,N33,N34,N35,N36,N37,N38,N39,N40,N41,N42,N43,N44,N45,N46,N47,N48,N49,N50,N51,N52,N53,N54,N55,N56,N57,N58,N59,N60,N61,N62,N63,n00,n01,n02,n03,n04,n05,n06,n07,n08,n09,n10,n11,n12,n13,n14,n15,n16,n17,n18,n19,n20,n21,n22,n23,n24,n25,n26,n27,n28,n29,n30,n31,n32,n33,n34,n35,n36,n37,n38,n39,n40,n41,n42,n43,n44,n45,n46,n47,n48,n49,n50,n51,n52,n53,n54,n55,n56,n57,n58,n59,n60,n61,n62,n63'.split(','))
KEYS_SHA = '1511ebb2c6a06316f2ce4ffba695288f5282e32986f5e44cab232f3b72c04be3'
PIN = {
    'src/core/math.rs': ('90a962c0e929d4605ec7ad24c3f7e6bc73bd42e14ea8d90eea3bcf605c9fb8a8', 'd11a5f55cfeb65d7594e30e65ca3601ed72fe91d74f84aa9459987127cd43030'),
    'src/ecs/bosses.rs': ('53e3596873364e643fc863bc1fc9503a40d0282e4fe4ea016bd7e022c2cbdce2', '00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30'),
    'src/ecs/components/combat.rs': ('48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4', 'c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2'),
    'src/ecs/mobs.rs': ('1f5e54c20135b345e827839e649f0ed1e6a47f1bb906d29e1aedcfcdc5d921ec', '33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd'),
    'src/ecs/systems/boss_ai.rs': ('09ec6bd8ae29c30af9911d240aaf96971416781a96d6bc4189b7317371dfb650', '7f66fee29627e8f25b08be6374e5c99bf10c09170412a46d3dc85061d272847c'),
    'src/ecs/systems/combat.rs': ('a08aaa17cea92f92a81a5880dfa837eb35afbadcb4e2685c2dd97fc4b1583f88', '549515559c51a57720fb3bb27af710e4d66c032fc93c310a867a02dd91bbd6cb'),
    'src/ecs/systems/coop.rs': ('f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53', 'f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7'),
    'src/ecs/systems/meditation.rs': ('4f17bddc9970c4b69334c824eac1f17819b63379d4c6b8cd7de8ee47460793d2', 'f42a2154e0b6283c53601001b29527a85b2890f9161829cbdd2b14e782434c09'),
    'src/ecs/systems/skills.rs': ('1f81a4d45a1f27c00f4a14ca9d6b64c001be571a233f54dae5d9e8ef406a8b64', 'b2f4ecac7c042248c8e134be161873a5b80d941fdf3ad9c208c020764af9ca9b'),
    'src/ecs/systems/tick.rs': ('541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18', '3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618'),
    'src/ecs/table.rs': ('f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2', '8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c'),
}
BOUNDARY = {
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::apply_perk_choice_with_presentation', 765, 27, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::apply_perk_choice_with_presentation', 773, 27, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::apply_perk_choice_with_presentation', 781, 27, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::apply_perk_choice_with_presentation', 792, 27, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::apply_perk_choice_with_presentation', 802, 27, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::apply_perk_choice_with_presentation', 811, 27, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/boss_ai.rs', 'ecs::systems::boss_ai::apply_perk_choice_with_presentation', 889, 13, False, 'borrow-mut', '~bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::collect_mob_deaths_and_drops::{closure#1}', 1271, 21, False, 'borrow-mut', '~bosses[].boss_health', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::collect_structure_deaths_and_rewards', 1413, 25, False, 'borrow-mut', '~bosses[].boss_health', 'ecs::components::combat::Health::heal'): ('ALREADY_WITNESSED', _CFG_0, (('boss_reward_health', 'P1.combat.structure_deaths', 'kernel.boss.roster'),)),
    ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::grant_boss_relic_reward', 1647, 9, False, 'borrow-mut', '~bosses[].boss_health', 'ecs::components::combat::Health::heal'): ('ALREADY_WITNESSED', _CFG_0, (('boss_reward_health', 'P1.combat.structure_deaths', 'kernel.boss.roster'),)),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::apply_pending_level_ups_with_presentation', 34, 17, False, 'borrow-mut', '~bosses[].boss_health', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::apply_pending_level_ups_with_presentation', 63, 13, False, 'borrow-mut', '~bosses[].boss_health', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 41, 19, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 68, 19, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 76, 21, False, 'borrow-mut', '~bosses[].boss_health', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 108, 19, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 114, 23, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 119, 27, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2234, 17, False, 'borrow-mut', '~mobs[].health', 'ecs::components::combat::Health::heal'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2344, 17, False, 'borrow-mut', '~mobs[].health', 'ecs::components::combat::Health::heal'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1299, 27, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1523, 15, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): ('READY_SCOPED_REVIEW', _CFG_0, ()),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_world_structures_with_presentation', 1937, 17, False, 'borrow-mut', '~mobs[].health', 'ecs::components::combat::Health::heal'): ('HOLD', _CFG_0, ()),
}
PROPOSAL = {
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 41, 19, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): {
        'phase': 'P1.skills.meditate',
        'owner': 'kernel.boss.roster',
        'read_role': 'bh@now',
        'write_role': 'bh@now',
        'physical': 'BossTable.boss_health[actor]',
        'leaves': (('R', 'current'), ('R', 'max'), ('W', 'current')),
        'guard': 'Called actor passed coop:329, velocity length^2 <25; current damage timer <=0 after its decrement; no valid candidate strictly within danger radius; after updated still_time>=1.2',
        'epoch': 'current serial per-actor Skills after levels/ray, after still timer update before shared XP and its later work',
        'same_row': 'explicit actor index passed by :330, receiver maps to the same boss_health column element; separate :40 max amount read not this terminal',
        'excluded': 'only own actor; no P7, XP/timer write, grid grant or runtime occurrence',
        'anchors': (('src/ecs/systems/tick.rs', 150, 'b47da371144b9432b03a067f46107d4b23edd0c3af1df7eb21eea4ebc96dc890'), ('src/ecs/systems/coop.rs', 320, '993ff4da69011c83c15013101e1c583597f7fb15ba7165f89662cfce582ee0fe'), ('src/ecs/systems/coop.rs', 329, '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c'), ('src/ecs/systems/coop.rs', 330, '660d0c902630cdb1eb486ce7dc30246d0d3ee43a25baef65be957439bbfbeda1'), ('src/ecs/systems/meditation.rs', 12, '5ff68e65a0b0c62917c3a851abd6d77ae1dcce94fafa04331510dac4d228ffa7'), ('src/ecs/systems/meditation.rs', 15, 'c6ee505aae5248cabec28fc3ef4cb0ec22becfb95c26c657e5f57923c5ac0e51'), ('src/ecs/systems/meditation.rs', 24, 'fd149ed20866b74dedfa68d5c7cdb90ab05e7e045cf05b4a5b3ceea59d76437f'), ('src/ecs/systems/meditation.rs', 25, '39559e5f52f0b94f38de4e3367d4a44021958e25b090cf60cf2283a90c56dada'), ('src/ecs/systems/meditation.rs', 27, 'f7da8f7391780531f5575ff8bfc5121a5e2a1d7ef13cef0dc820ca7a5c66a291'), ('src/ecs/systems/meditation.rs', 31, '16d13566d3b0f66502cdfcc0935e5c5e71eb4f00e133453b3710dcdbdd0e6651'), ('src/ecs/systems/meditation.rs', 34, '4fefcbc42072875c8f98395de6567767d524425ebc7ec93454e45b33166ccfa3'), ('src/ecs/systems/meditation.rs', 40, '6b7d3263b2fb6b51c4dcb12bb785bf36444bb122fa2d9d8f8cd55439940cf368'), ('src/ecs/systems/meditation.rs', 41, '35f7a5474cf80fac8b8ceaacd7813024b3b6ead8d56320837a8ddbbd7bead1d2')),
        'edges': ('skills_stage', 'meditation'),
        'source_line_sha': '35f7a5474cf80fac8b8ceaacd7813024b3b6ead8d56320837a8ddbbd7bead1d2',
    },
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 68, 19, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): {
        'phase': 'P1.skills.meditate',
        'owner': 'kernel.boss.roster',
        'read_role': 'bh@now',
        'write_role': 'bh@now',
        'physical': 'BossTable.boss_health[actor]',
        'leaves': (('R', 'current'), ('R', 'max'), ('W', 'current')),
        'guard': "own mushroom level positive and current function's still flag true; updated mushroom timer >=0.4; no new liveness test here",
        'epoch': 'current actor after earlier Meditation/XP effects if reached and after updating its mushroom timer, before the other-slot loop',
        'same_row': 'same packed actor index; :66 argument read is separate, use then-current max inside heal as well',
        'excluded': 'no P7, other :76, alive recheck, distance/timer write or positive/finite amount assumption',
        'anchors': (('src/ecs/systems/coop.rs', 329, '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c'), ('src/ecs/systems/coop.rs', 330, '660d0c902630cdb1eb486ce7dc30246d0d3ee43a25baef65be957439bbfbeda1'), ('src/ecs/systems/meditation.rs', 12, '5ff68e65a0b0c62917c3a851abd6d77ae1dcce94fafa04331510dac4d228ffa7'), ('src/ecs/systems/meditation.rs', 45, '1730f4eb3bcd58f6bbcdd1b91fac38014201d1d5a937c638684c20a20f9669c9'), ('src/ecs/systems/meditation.rs', 46, 'a42510bb92b39849e5d73c3240ad11d401615f23fcba255633fbe17d6bc33ced'), ('src/ecs/systems/meditation.rs', 59, '2d01712b1966c99aa80a174408821d56dabd75d0a4d60b15d232de237e517177'), ('src/ecs/systems/meditation.rs', 60, '9ea1535b8bc2d80715e5cb272fc1f442115562fb0cd75d493590d3779b1e5b6c'), ('src/ecs/systems/meditation.rs', 62, '60aa3eb7437e5f1173fb6168ad42756410587d8da562e78f834d7d3628e750fa'), ('src/ecs/systems/meditation.rs', 65, 'f9b2d13eb16ee58064d897bfcdceb2c7abff9ed825bb5ad9e31418417a436177'), ('src/ecs/systems/meditation.rs', 66, '3eb2630f58e135c8a1ba098ce307008138def02188d4f16bc49f5dbd442f8065'), ('src/ecs/systems/meditation.rs', 68, '35f7a5474cf80fac8b8ceaacd7813024b3b6ead8d56320837a8ddbbd7bead1d2'), ('src/ecs/systems/meditation.rs', 73, '1214c5a1c9bfc508e92ac3acc98c081f1c3e698368982a9566fd3d46dc7b6eb5')),
        'edges': ('skills_stage', 'meditation'),
        'source_line_sha': '35f7a5474cf80fac8b8ceaacd7813024b3b6ead8d56320837a8ddbbd7bead1d2',
    },
    ('anti_vs_sim', 'src/ecs/systems/meditation.rs', 'ecs::systems::meditation::update_meditation_with_presentation', 114, 23, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): {
        'phase': 'P1.skills.meditate',
        'owner': 'kernel.boss.roster',
        'read_role': 'bh@now',
        'write_role': 'bh@now',
        'physical': 'BossTable.boss_health[actor]',
        'leaves': (('R', 'current'), ('R', 'max'), ('W', 'current')),
        'guard': 'visited other i has positive mycelium, still and alive; its heal at :108 completed, then explicit own actor alive :113 and inclusive distance check',
        'epoch': 'same per-actor phase after the selected other i effect, before any subsequent j work; no inference of other health rights',
        'same_row': "target is original caller's [actor], not the healer i or a subsequent j",
        'excluded': 'no :108/119 grant, P7, outcome, health retention or generic writes',
        'anchors': (('src/ecs/systems/coop.rs', 329, '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c'), ('src/ecs/systems/coop.rs', 330, '660d0c902630cdb1eb486ce7dc30246d0d3ee43a25baef65be957439bbfbeda1'), ('src/ecs/systems/meditation.rs', 99, '2f8ee0c9cc0ec48fedf5cfde14dcd241d9ffbe67449e6b607d8952260b4565bd'), ('src/ecs/systems/meditation.rs', 100, 'bc88ef4268038e97ab077a91ffc156eed6bd2cf24029fd83fcbc4170666fae8d'), ('src/ecs/systems/meditation.rs', 101, 'c928cc30ea8c3e08120abbe2fa9fcd149905c0307e9a2a6eb1bd4800e4e0cfed'), ('src/ecs/systems/meditation.rs', 105, 'b3b35d8fe5f78f4163e9c7403e6f191d9e1ddc87c8340657da7d15aa3b8cac8f'), ('src/ecs/systems/meditation.rs', 108, 'e5ef1807bac135436b7817bdfd30b9ac40d43935f0637ffc5246b873db72b372'), ('src/ecs/systems/meditation.rs', 110, 'ad5178c81fcbb9aad14d22a0cd25987e5fac5dbc9d7f8faacbc08e3f852cc6b4'), ('src/ecs/systems/meditation.rs', 113, '9cb12eb8ae3743e55ac069282909d3f2b50ffc8e258d53851246dccf94108d23'), ('src/ecs/systems/meditation.rs', 114, '1159def3a085b40da2e60fe0f1e4e9e9ef706c8a0be218340a463827ceffd25b'), ('src/ecs/systems/meditation.rs', 117, 'fb449dc94978f888ec38d8dc824d9bdbf21105f5d83b94b9ddf437f29792480e'), ('src/ecs/bosses.rs', 87, 'c92f14adb83eb61f78d611c7f8d5f486978919b116f505a05f43151b549c3f19')),
        'edges': ('skills_stage', 'meditation'),
        'source_line_sha': '1159def3a085b40da2e60fe0f1e4e9e9ef706c8a0be218340a463827ceffd25b',
    },
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2234, 17, False, 'borrow-mut', '~mobs[].health', 'ecs::components::combat::Health::heal'): {
        'phase': 'P1.skills.heroes',
        'owner': 'kernel.mob.health-status-resistance',
        'read_role': 'mh@now',
        'write_role': 'mh@now',
        'physical': 'MobTable.visible.health[slot]',
        'leaves': (('R', 'current'), ('R', 'max'), ('W', 'current')),
        'guard': 'drain staged (mob_idx,hero_pos), retain gem scan counted absorbed>0, get_mut(mob_idx) returns Some; no second liveness check within this consume',
        'epoch': 'current shared hero pass at ordered gem absorption before deferred hole/clone materialization',
        'same_row': 'checked current packed index mob_idx flows through get_mut->row_mut->visible.health[slot]; earlier staging is not a universal liveness or retention proof',
        'excluded': 'not P7 (owner absent there), no borrowed previous hit/source role, no gem membership or other healing proof',
        'anchors': (('src/ecs/systems/coop.rs', 339, '866da0b5f7dc942f2902a21dd10935739379c0f32010240643aaea66b18fea2d'), ('src/ecs/systems/coop.rs', 340, '076a3d391924520da81c327efec032040a48fc9bbed7372509442fa2d43e01e8'), ('src/ecs/systems/skills.rs', 2048, '5c8a753a9360f066ad91fb72c7d0533548a8e0cd1778dcdeac7c6e240df0d47e'), ('src/ecs/systems/skills.rs', 2049, 'd312d4020a29b73447d2747a5ca53740c4fa9bd2b1c0d5c602b9dd4ce2cbccc9'), ('src/ecs/systems/skills.rs', 2052, 'e592aba279763fa1466862dab2a2c581c86acb0f8327f114c5d58d0ae22e067e'), ('src/ecs/systems/skills.rs', 2108, '037aa2100f083a8897a358205f0573006fc6192cd652467042d2b198001a398c'), ('src/ecs/systems/skills.rs', 2110, '0607a74cc3ce75ba955b7bc9848160b16e963d55df974cc940531f97126e5d4c'), ('src/ecs/systems/skills.rs', 2221, 'cadbfe1d4eb56edd43a979b93ffdd6455e9112d9d6379c86c70214cb081706c3'), ('src/ecs/systems/skills.rs', 2223, '1cd40d0e664ce244c43b14b6daa6a7d6d64bab976cb4a0d75f31b322f5e6396f'), ('src/ecs/systems/skills.rs', 2224, 'd5962771282ce48bf50aa24dc51bd42725c681962b709064bd4f6a2fc6ff1df2'), ('src/ecs/systems/skills.rs', 2231, '1db05813271fba903398ebf43ef9d8fe98a44a2f692c7e8e2c945b9af1cbb2fa'), ('src/ecs/systems/skills.rs', 2233, '8bfb0c418a39d351d9cdb3687eb962c2492f5169e3855cb91234113b71b0d261'), ('src/ecs/systems/skills.rs', 2234, 'a16207bd7c756e7cec9fc1316177fefe85da6846891bd938dc4f334ba0f865fe'), ('src/ecs/mobs.rs', 498, 'b798636d5ee232c0b74cdfbda7b53b3412cab5d0eff018f3331e8fe11bfaaedd'), ('src/ecs/mobs.rs', 499, '19ab9ba99468912b04a20326ca794a83a83e6fb7beb494b048e6b52a1625deef'), ('src/ecs/mobs.rs', 510, 'cc4f6c2b6d0d81e5f6c586f61e7fffa75c318cba0251968d7f1d7df9b6ede2e2')),
        'edges': ('skills_stage', 'heroes', 'absorbed_row'),
        'source_line_sha': 'a16207bd7c756e7cec9fc1316177fefe85da6846891bd938dc4f334ba0f865fe',
    },
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2344, 17, False, 'borrow-mut', '~mobs[].health', 'ecs::components::combat::Health::heal'): {
        'phase': 'P1.skills.heroes',
        'owner': 'kernel.mob.health-status-resistance',
        'read_role': 'mh@now',
        'write_role': 'mh@now',
        'physical': 'MobTable.visible.health[slot]',
        'leaves': (('R', 'current'), ('R', 'max'), ('W', 'current')),
        'guard': 'drain staged heal ID and amount, re-find ID in current visible row order, row_mut uses returned slot; :2343 must be alive then heal',
        'epoch': 'current after preceding shared hero queues/appends for this staged heal, before its own write',
        'same_row': 'same visible ID-selected row as :2343, no stale earlier slot identity or borrow inference',
        'excluded': 'no P7 missing health owner, earlier :2343 already R not this RW, no retain/heal elsewhere or table-level rights',
        'anchors': (('src/ecs/systems/coop.rs', 339, '866da0b5f7dc942f2902a21dd10935739379c0f32010240643aaea66b18fea2d'), ('src/ecs/systems/coop.rs', 340, '076a3d391924520da81c327efec032040a48fc9bbed7372509442fa2d43e01e8'), ('src/ecs/systems/skills.rs', 2206, '102df82a435603866079dae5dc64d19f9ff51655cd76149258812d575902352d'), ('src/ecs/systems/skills.rs', 2207, '7a37f0f0bf1aade4458cade3d0487d83007cf21be92d6146481b4c001a82c07b'), ('src/ecs/systems/skills.rs', 2340, 'bfd8178ea3de89519c7a9d5358dc3c01314b942af361732e661627f7b0b98dec'), ('src/ecs/systems/skills.rs', 2341, '5062e19dbf0a38f32c25d9b131292cd36b680d29c2b7a0dfe201abc62d218735'), ('src/ecs/systems/skills.rs', 2342, 'cd4288d83616b7789dca766688043b826da84e6299cb5ce184c179abbfa84859'), ('src/ecs/systems/skills.rs', 2343, 'cee7541a1ba41ebaf690ce4ff860f4e7fd920ecfb9ae0ce4e641d31297b1a917'), ('src/ecs/systems/skills.rs', 2344, 'ab4028803c969cec12d15b5fa3de01dca8d1b6413f0b6de99d7e169114b12b1f'), ('src/ecs/mobs.rs', 144, 'ef558f47b1597be6f6a305d6a5010402fc2de920b81152c1eeab2a65efcfa227'), ('src/ecs/mobs.rs', 404, 'bdf7b2cc608e1e7f84a9579782b99d7dc904a7da7e80c551318c39c7f508757e'), ('src/ecs/mobs.rs', 505, 'f691ca5713ed6b16d7dfcfba263ddd9b0302b4aa477251ca10e43e37c76d68cd'), ('src/ecs/mobs.rs', 510, 'cc4f6c2b6d0d81e5f6c586f61e7fffa75c318cba0251968d7f1d7df9b6ede2e2')),
        'edges': ('skills_stage', 'heroes', 'visible_id', 'hero_row'),
        'source_line_sha': 'ab4028803c969cec12d15b5fa3de01dca8d1b6413f0b6de99d7e169114b12b1f',
    },
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1299, 27, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): {
        'phase': 'P1.skills.personal',
        'owner': 'kernel.boss.roster',
        'read_role': 'bh@now',
        'write_role': 'bh@now',
        'physical': 'BossTable.boss_health[actor]',
        'leaves': (('R', 'current'), ('R', 'max'), ('W', 'current')),
        'guard': 'actor passed the call-site alive gate at :329; reached owned weapon after cooldown update <=0 and exact BloodDeluge arm, after its pool-staging loop',
        'epoch': 'current selected actor in personal Skills after Meditation, before deferred physics/hit resolution',
        'same_row': 'actor argument at :331 indexes same health column; amount effective_damage*0.15 is from selected weapon, independent of actual hits',
        'excluded': 'no per-hit proof, pool staging permission, generic grant, extra write, or rechecked liveness',
        'anchors': (('src/ecs/systems/tick.rs', 150, 'b47da371144b9432b03a067f46107d4b23edd0c3af1df7eb21eea4ebc96dc890'), ('src/ecs/systems/coop.rs', 329, '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c'), ('src/ecs/systems/coop.rs', 330, '660d0c902630cdb1eb486ce7dc30246d0d3ee43a25baef65be957439bbfbeda1'), ('src/ecs/systems/coop.rs', 331, '4035f61af2ee9907e7f86b8b9795e0b7eed90bf6ce72275f96045c7d49382bd2'), ('src/ecs/systems/skills.rs', 164, '69101f91b41d601e8e86b810505674d4003aabec0b74460ee2a83c10e6cb970d'), ('src/ecs/systems/skills.rs', 210, '678e4acec628fd580339b7561c7225908e76dcbdcb30e84cac9779147fac6c03'), ('src/ecs/systems/skills.rs', 213, '3385eab8c196b6164c8a4d07dbb51d4848183f3b3dbd8409dd070aba511cf960'), ('src/ecs/systems/skills.rs', 214, 'e99d9068762acf6950b0852999ac767a2da1e271144f148225087da49d8765d9'), ('src/ecs/systems/skills.rs', 215, '5910171c39619797f0e83db1d1eb8aafff5aa64420d594f3e55f9864ac198a81'), ('src/ecs/systems/skills.rs', 217, 'b8eb34270e6b780f1edf7c5dc48c5835266dd11b2dc210d73bd246b524d87701'), ('src/ecs/systems/skills.rs', 222, '822358c67608bd3876bd7b5ee52deb0e2507db74761ce5bddd3debf83d411a97'), ('src/ecs/systems/skills.rs', 1280, '8382381a122bef6a355c36c2f98f5f44e57a1b920c838e892cca62418847d63c'), ('src/ecs/systems/skills.rs', 1289, 'ce8489d17684fc47607a4bd35ddb3510ce5a3ccdeaf1b3cc4d9180f585c4caee'), ('src/ecs/systems/skills.rs', 1299, '5a51be29254500c639272c1ee6f0d300f2e56323f13956c68fb462beec8d4140')),
        'edges': ('skills_stage', 'personal'),
        'source_line_sha': '5a51be29254500c639272c1ee6f0d300f2e56323f13956c68fb462beec8d4140',
    },
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1523, 15, False, 'borrow-mut', 'bosses.boss_health[]', 'ecs::components::combat::Health::heal'): {
        'phase': 'P1.skills.personal',
        'owner': 'kernel.boss.roster',
        'read_role': 'bh@now',
        'write_role': 'bh@now',
        'physical': 'BossTable.boss_health[actor]',
        'leaves': (('R', 'current'), ('R', 'max'), ('W', 'current')),
        'guard': 'current own inventory hp_regen>0 after weapon buffer restoration on the same selected actor; no added amount or live gate at this exact call',
        'epoch': 'current actor after the personal weapon loop and before Death Ray resolution',
        'same_row': 'direct same [actor] as restored inventory; amount hp_regen*dt is already evaluated',
        'excluded': 'no P7, harm/heal elsewhere, new rights, guarantee resulting HP grew, or adjacent :1518 write',
        'anchors': (('src/ecs/systems/coop.rs', 329, '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c'), ('src/ecs/systems/coop.rs', 330, '660d0c902630cdb1eb486ce7dc30246d0d3ee43a25baef65be957439bbfbeda1'), ('src/ecs/systems/coop.rs', 331, '4035f61af2ee9907e7f86b8b9795e0b7eed90bf6ce72275f96045c7d49382bd2'), ('src/ecs/systems/skills.rs', 164, '69101f91b41d601e8e86b810505674d4003aabec0b74460ee2a83c10e6cb970d'), ('src/ecs/systems/skills.rs', 1518, '5d93cbc36fe213de8f6555259ec4aa0e3dd10719db80a46825986f55a7e9349b'), ('src/ecs/systems/skills.rs', 1521, '59e28591f813eb368dfea14d9510dfa89b4a722645bb70b92682fa43b5eeabea'), ('src/ecs/systems/skills.rs', 1522, '15f4f8d54d54459fa1a3d7a50a637cc8e4524b6e9918edc80fc91b4a6c9ab79e'), ('src/ecs/systems/skills.rs', 1523, 'a6254ca244ab2ec59c9bf8ee9720f0f60597a377c8e04d7a3b2a201af1efd3c9'), ('src/ecs/systems/skills.rs', 1527, '7eac8ffcb4349dcff117997f6c24e35a6aa080241c6ebbb24eec08523958cf0b')),
        'edges': ('skills_stage', 'personal'),
        'source_line_sha': 'a6254ca244ab2ec59c9bf8ee9720f0f60597a377c8e04d7a3b2a201af1efd3c9',
    },
}
EDGES = {
    'absorbed_row': (('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2233, 38, False, 'borrow-mut', 'mobs', 'ecs::mobs::MobTable::get_mut'), _CFG_0),
    'hero_row': (('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2342, 30, False, 'borrow-mut', 'mobs', 'ecs::mobs::MobTable::row_mut'), _CFG_0),
    'heroes': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 340, 91, False, 'borrow-mut', '*', 'ecs::systems::skills::update_heroes_and_clones_with_presentation'), _CFG_0),
    'meditation': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 330, 96, False, 'borrow-mut', '*', 'ecs::systems::meditation::update_meditation_with_presentation'), _CFG_0),
    'personal': (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 331, 88, False, 'borrow-mut', '*', 'ecs::systems::skills::update_skills_with_presentation'), _CFG_0),
    'skills_stage': (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 150, 67, False, 'borrow-mut', '*', 'ecs::systems::coop::update_all_boss_effects_with_presentation'), _CFG_0),
    'visible_id': (('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_heroes_and_clones_with_presentation', 2341, 35, False, 'borrow', 'mobs', 'ecs::mobs::MobTable::visible'), _CFG_0),
}
PHASE_PINS = {
    'P1.skills.heroes': {
        'id': 'P1.skills.heroes',
        'checkpoint': 'P1',
        'source_refs': ['src/ecs/systems/coop.rs:340', 'src/ecs/systems/skills.rs:2284'],
        'reads': ['mi@now', 'mh@now', 'bid@now', 'bp@now', 'g@now', 'id@now'],
        'writes': ['mi@now', 'mv@now', 'mh@now', 'pr@now', 'rng@active', 'sink@view', 'pools@now', 'st@now', 'g@now', 'id@now'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'hero/clone owner selectors',
        'order': 'last shared Skills pass',
        'apply': 'typed changes before Movement snapshots',
        'reduction': 'stable actor visits',
        'cfg': 'stock_and_diagnostic',
        'parallelism': 'serial',
        'resources': ['kernel.boss.roster', 'kernel.core.time-and-random', 'kernel.gems', 'kernel.mob.health-status-resistance', 'kernel.mobs', 'kernel.pools-and-holes', 'kernel.projectiles', 'kernel.structures', 'kernel.world.identity-and-contributors', 'view.effects.workset'],
        'ownership': 'World authoritative or declared sink/scratch, by field reference',
        'scope_note': 'direct phase contract Clone commit mutates the World allocator before append; scratch queue is not membership and this path does not increase Director spawn count.',
    },
    'P1.skills.meditate': {
        'id': 'P1.skills.meditate',
        'checkpoint': 'P1',
        'source_refs': ['src/ecs/systems/coop.rs:330', 'src/ecs/systems/coop.rs:319', 'src/ecs/systems/coop.rs:320', 'src/ecs/systems/coop.rs:329', 'src/ecs/systems/meditation.rs:10', 'src/ecs/systems/meditation.rs:15', 'src/ecs/systems/meditation.rs:16', 'src/ecs/systems/meditation.rs:24'],
        'reads': ['bh@now', 'bp@now', 'bi@now', 'bdt@now'],
        'writes': ['bh@now', 'bp@now', 'bi@now', 'sink@view', 'bdt@now'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'live current Boss',
        'order': 'after ray before personal Skills',
        'apply': 'per-actor status',
        'reduction': 'none',
        'cfg': 'stock_and_diagnostic',
        'parallelism': 'serial',
        'resources': ['kernel.boss.inventory', 'kernel.boss.roster', 'view.effects.workset'],
        'ownership': 'World authoritative or declared sink/scratch, by field reference',
        'scope_note': 'direct phase contract',
    },
    'P1.skills.personal': {
        'id': 'P1.skills.personal',
        'checkpoint': 'P1',
        'source_refs': ['src/ecs/systems/coop.rs:331', 'src/ecs/systems/skills.rs:1313', 'src/ecs/systems/skills.rs:1317', 'src/ecs/systems/skills.rs:1327', 'src/ecs/systems/skills.rs:1329', 'src/ecs/systems/skills.rs:1330'],
        'reads': ['bh@now', 'bi@now', 'bs@now', 'bid@now', 'bp@now', 'grid@retained', 'mi@now', 'mh@now', 'mv@now', 'fifo@queued'],
        'writes': ['bh@now', 'bi@now', 'bs@now', 'pr@now', 'fifo@queued', 'drain@queued', 'mh@now', 'ss@scratch', 'rng@active', 'sink@view', 'pools@now'],
        'source_epoch': 'explicit before/current/active/derived/grant tags defined in phases and P1 editions',
        'query': 'live selected slot and owned skills',
        'order': 'within same actor step, before possible slot0 structures',
        'apply': 'direct effects or ordered deferred damage',
        'reduction': 'typed per-ability order',
        'cfg': 'stock_and_diagnostic',
        'parallelism': 'serial',
        'resources': ['kernel.boss.inventory', 'kernel.boss.roster', 'kernel.core.time-and-random', 'kernel.mob.health-status-resistance', 'kernel.mobs', 'kernel.pools-and-holes', 'kernel.projectiles', 'kernel.skills.scratch', 'kernel.spatial-grid', 'sim.combat.damage_fifo', 'sim.combat.queued_damage_heal', 'view.effects.workset'],
        'ownership': 'World authoritative or declared sink/scratch, by field reference',
        'scope_note': 'Delegate family columns listed; remaining active variant leaves beyond this spine. The named aura producer reads current queue length at :1313/:1327, appends exact mob IDs and makes one linked receipt only for a nonempty range. No health debit or healing is committed by this producer.',
    },
}
ROOT_OWNER = {
    'bosses': 'kernel.boss.roster',
    'mobs': 'kernel.mobs',
}
RESOURCES = {
    'bh': {'id': 'bh', 'dataset': 'kernel.boss.roster', 'type': 'boss_health:Health(current/max:f32)/Resistances', 'owner': 'BossTable', 'storage': 'authority/derived/compound as declared', 'source': 'src/ecs/world.rs', 'line': 238},
    'mh': {'id': 'mh', 'dataset': 'kernel.mob.health-status-resistance', 'type': 'Health/StatusEffects/Resistances/last_hit_boss_id:Option<u8>', 'owner': 'MobTable', 'storage': 'authority/derived/compound as declared', 'source': 'src/ecs/world.rs', 'line': 26},
}
SOURCE_GUARDS = (('src/ecs/components/combat.rs', 22, 'f0a177189d3cfcc0f3b16b0e5a95c7683be4014c7a411ece016d3d569f589586'), ('src/ecs/components/combat.rs', 23, 'bd1f153f7d443a42d23a34dd3d3be9aeaf49be6b22126fa890fec7f78c0149f8'), ('src/ecs/bosses.rs', 45, '89e0de5864dd70158aa2448a19ba32a4b0827b1463b75a471b50c1caae403853'), ('src/ecs/table.rs', 168, 'd506719379451c7c162f16adf36ccae9ef88e4becb6818b4aea404a24f087873'), ('src/ecs/systems/coop.rs', 329, '7baa7e75a395eb91f5055f7854d17e874b1e071cffd4a25c797f2ab7abc71a9c'), ('src/ecs/systems/coop.rs', 330, '660d0c902630cdb1eb486ce7dc30246d0d3ee43a25baef65be957439bbfbeda1'), ('src/ecs/systems/coop.rs', 331, '4035f61af2ee9907e7f86b8b9795e0b7eed90bf6ce72275f96045c7d49382bd2'), ('src/ecs/systems/coop.rs', 340, '076a3d391924520da81c327efec032040a48fc9bbed7372509442fa2d43e01e8'), ('src/ecs/systems/meditation.rs', 24, 'fd149ed20866b74dedfa68d5c7cdb90ab05e7e045cf05b4a5b3ceea59d76437f'), ('src/ecs/systems/meditation.rs', 34, '4fefcbc42072875c8f98395de6567767d524425ebc7ec93454e45b33166ccfa3'), ('src/ecs/systems/meditation.rs', 41, '35f7a5474cf80fac8b8ceaacd7813024b3b6ead8d56320837a8ddbbd7bead1d2'), ('src/ecs/systems/meditation.rs', 60, '9ea1535b8bc2d80715e5cb272fc1f442115562fb0cd75d493590d3779b1e5b6c'), ('src/ecs/systems/meditation.rs', 65, 'f9b2d13eb16ee58064d897bfcdceb2c7abff9ed825bb5ad9e31418417a436177'), ('src/ecs/systems/meditation.rs', 68, '35f7a5474cf80fac8b8ceaacd7813024b3b6ead8d56320837a8ddbbd7bead1d2'), ('src/ecs/systems/meditation.rs', 108, 'e5ef1807bac135436b7817bdfd30b9ac40d43935f0637ffc5246b873db72b372'), ('src/ecs/systems/meditation.rs', 113, '9cb12eb8ae3743e55ac069282909d3f2b50ffc8e258d53851246dccf94108d23'), ('src/ecs/systems/meditation.rs', 114, '1159def3a085b40da2e60fe0f1e4e9e9ef706c8a0be218340a463827ceffd25b'), ('src/ecs/systems/meditation.rs', 119, '2d6b6d22661b03bd43f26b946090fdf52f56ef44536c47022978f6a52a399038'), ('src/ecs/systems/skills.rs', 215, '5910171c39619797f0e83db1d1eb8aafff5aa64420d594f3e55f9864ac198a81'), ('src/ecs/systems/skills.rs', 1280, '8382381a122bef6a355c36c2f98f5f44e57a1b920c838e892cca62418847d63c'), ('src/ecs/systems/skills.rs', 1299, '5a51be29254500c639272c1ee6f0d300f2e56323f13956c68fb462beec8d4140'), ('src/ecs/systems/skills.rs', 1522, '15f4f8d54d54459fa1a3d7a50a637cc8e4524b6e9918edc80fc91b4a6c9ab79e'), ('src/ecs/systems/skills.rs', 1523, 'a6254ca244ab2ec59c9bf8ee9720f0f60597a377c8e04d7a3b2a201af1efd3c9'), ('src/ecs/systems/skills.rs', 2231, '1db05813271fba903398ebf43ef9d8fe98a44a2f692c7e8e2c945b9af1cbb2fa'), ('src/ecs/systems/skills.rs', 2233, '8bfb0c418a39d351d9cdb3687eb962c2492f5169e3855cb91234113b71b0d261'), ('src/ecs/systems/skills.rs', 2234, 'a16207bd7c756e7cec9fc1316177fefe85da6846891bd938dc4f334ba0f865fe'), ('src/ecs/systems/skills.rs', 2341, '5062e19dbf0a38f32c25d9b131292cd36b680d29c2b7a0dfe201abc62d218735'), ('src/ecs/systems/skills.rs', 2343, 'cee7541a1ba41ebaf690ce4ff860f4e7fd920ecfb9ae0ce4e641d31297b1a917'), ('src/ecs/systems/skills.rs', 2344, 'ab4028803c969cec12d15b5fa3de01dca8d1b6413f0b6de99d7e169114b12b1f'), ('src/ecs/mobs.rs', 499, '19ab9ba99468912b04a20326ca794a83a83e6fb7beb494b048e6b52a1625deef'), ('src/ecs/mobs.rs', 505, 'f691ca5713ed6b16d7dfcfba263ddd9b0302b4aa477251ca10e43e37c76d68cd'), ('src/ecs/mobs.rs', 510, 'cc4f6c2b6d0d81e5f6c586f61e7fffa75c318cba0251968d7f1d7df9b6ede2e2'), ('src/ecs/systems/coop.rs', 31, '7d364ffc29619a0b8d269912e99bcbe36dd9821b95bad9cdaed7bcb2fe34f48a'), ('src/ecs/systems/coop.rs', 59, '0a79409116075dab657b1c2e7ed8c058cd2e9e89157cfc83f0c8dc13c1b36909'), ('src/ecs/systems/boss_ai.rs', 622, '6634815a802d2a20ade7d5ab89d2214c2d84f5e535e5ccbbc12783c70e4fecfa'), ('src/ecs/systems/boss_ai.rs', 635, 'ea746c352f739545879af9e1f703cdc7e6b90bdcd2afed0acbedd041879dabd0'), ('src/ecs/systems/boss_ai.rs', 644, '5e0d10c4d29b4772cd86e113220f58aaec712dcfc294fd7efc4003cff6c9d489'), ('src/ecs/systems/boss_ai.rs', 650, 'a4d65dce623b7eaeedc274391861c647a010028fa0b5d8403ba78401f042a70a'), ('src/ecs/systems/boss_ai.rs', 657, 'fca591f7fe39b5e321d9b8530b4b57a060f97f5350ccae2b66bedf323c9a8631'), ('src/ecs/systems/boss_ai.rs', 658, 'afa688d2c18a983e9cdfea9d605dd15a395f28dad39d3d9c2efe8f5a227384bb'), ('src/ecs/systems/boss_ai.rs', 659, 'ac3f37c1c5de3109231bad6704325c95d035b65da315b3e3b42d51f474bf42b5'), ('src/ecs/systems/boss_ai.rs', 663, '25f8d3948a310258f4a189b75c2af31fa9f0a5045afd16b8893ff45e49d07122'), ('src/core/math.rs', 217, '99bc58ba594b3e48363d0ff646132bd4a7173b23d50143ad23d59342e2a87142'), ('src/core/math.rs', 223, '8cf44ff03792f478d1a0dca4e044a1a3074b22f6e63b828a9e759adb536f792a'), ('src/core/math.rs', 225, 'fc21009d90fffa957ca33d891ffc66a5dd84c157023b565a618cf0e49eaa97e5'))
EDGE_LOOKUP = {(s[0],s[1],s[3],s[4],s[8]):(s,t) for s,t in EDGES.values()}

from hashlib import sha256
import csv
from io import StringIO

KIND = "health_heal_group"
NAME = "world-health-heal-group.tsv"
SIM = "anti_vs_sim"
APP = "Anti_VS"
WIN = "x86_64-pc-windows-msvc"
GNU = "x86_64-unknown-linux-gnu"
CALLEE = "ecs::components::combat::Health::heal"
ALL = frozenset(f"{case}{i:02}" for case in ("N","n") for i in range(64))
HFILE = "src/ecs/components/combat.rs"
WIN_COMPILER_RAW = "48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4"
HEALTH_LF = "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2"
LEAVES = (("R","current"),("R","max"),("W","current"))
ROW = {
    "bosses.boss_health[]": ("bh","kernel.boss.roster","BossTable.boss_health[actor]"),
    "~mobs[].health": ("mh","kernel.mob.health-status-resistance","MobTable.visible.health[slot]"),
}

def need(check,why):
    if not check:
        raise ValueError(why)

def h(raw):
    return sha256(raw).hexdigest()

def src(root):
    return {n:(root/n).read_bytes() for n in PIN}

def typed(s):
    return tuple(getattr(s,n) for n in ("target","file","body","line","column","expanded","mode","place","call"))

def unit_check(units,tags):
    triples = {u["key"]["triple"] for u in units}
    need(len(triples)==1 and triples<={WIN,GNU} and tags.get("dev-stock-000")=="N00",
         "unsupported native target/profile")
    triple = next(iter(triples))
    for target,kind,features in ((APP,"bin",["default","iroh-net"]),(SIM,"lib",[])):
        u = [x for x in units if x["profile"]=="dev-stock-000" and x["key"]["target"]==target and not x["key"]["test"]]
        want = {"triple":triple,"package":target,"target":target,"kind":kind,"features":features,"test":False,"debug_assertions":True}
        need(len(u)==1 and u[0]["key"]==want, "unsupported or duplicate stock native APP/SIM unit")

def exact_sources(blobs):
    need(set(blobs)==set(PIN) and PIN[HFILE]==(WIN_COMPILER_RAW,HEALTH_LF),"exact source set")
    lines = {}
    for name,(raw_sha,lf_sha) in PIN.items():
        raw = blobs[name]
        lf = raw.replace(b"\r\n",b"\n")
        need(h(raw) in {raw_sha,lf_sha} and b"\r" not in lf and h(lf)==lf_sha,
             "stale raw/LF source "+name)
        lines[name] = lf.decode("utf-8").splitlines()
    a = lines[HFILE]
    need([l.strip() for l in a[59:62]]==[
         "pub fn heal(&mut self, amount: f32) {",
         "self.current = (self.current + amount).min(self.max);","}"]
         and [l.strip() for l in a[21:23]]==["pub current: f32,","pub max: f32,"],
         "the only Health::heal terminal must read current,max then write current")
    for file,line,pin in SOURCE_GUARDS:
        need(h(lines[file][line-1].encode())==pin, "stale bound lexical guard "+file+":"+str(line))
    for key,row in PROPOSAL.items():
        need(h(lines[key[1]][key[3]-1].encode())==row["source_line_sha"], "stale terminal text")
        for file,line,pin in row["anchors"]:
            need(h(lines[file][line-1].encode())==pin, "stale exact epoch/row/guard source "+file+":"+str(line))

def check_access(key,row):
    resource,owner,physical = ROW[key[7]]
    need((row["owner"],row["physical"],row["read_role"],row["write_role"],row["leaves"])
         ==(owner,physical,resource+"@now",resource+"@now",LEAVES),
         "not exact current,max reads and current write on the same physical row")
    return resource

def registry_check(registry,phases,resources,owners,data):
    rr = {r["id"]:r for r in registry["systems"]}
    back = {r["dataset"]:r["systems"] for r in registry["dataset_system_join"]}
    d = {r["id"]:r for r in data["datasets"]}
    ras = {r["id"]:r for r in registry["authority_resources"]}
    need(len(rr)==len(registry["systems"]) and len(back)==len(registry["dataset_system_join"])
         and len(d)==len(data["datasets"]) and len(ras)==len(registry["authority_resources"]),
         "ambiguous forward/reverse physical registry")
    need(all(owners.get(k)==v for k,v in ROOT_OWNER.items()), "wrong physical World root")
    for res,want in RESOURCES.items():
        need(ras.get(res)==resources.get(res)==want, "stale exact physical resource "+res)
    for key,row in PROPOSAL.items():
        check_access(key,row)
        phase,owner = row["phase"],row["owner"]
        need(phase in rr and rr[phase]==phases.get(phase) and owner in d
             and rr[phase]["resources"].count(owner)==1 and back.get(owner,[]).count(phase)==1,
             "missing reciprocal precise issuer dataset")
        p = rr[phase]
        need(p["reads"].count(row["read_role"])==1, "missing exact existing R role")
        need(p["writes"].count(row["write_role"])==1, "missing exact existing W role")
        need(p==PHASE_PINS[phase], "stale exact issuer/row scope or epoch")
    w = rr.get("P1.skills.structures",{})
    need(w.get("writes",[]).count("mh@now")==1 and "mh@now" not in w.get("reads",[])
         and "kernel.mob.health-status-resistance" not in rr.get("P7.skills.hero_clone",{}).get("resources",[]),
         "excluded write-only/other phase changed; re-review separately")

def expected():
    return {k:{(r["phase"],r["owner"])} for k,r in PROPOSAL.items()}

def require_binding(s,pairs,tags):
    k = typed(s)
    need(k in PROPOSAL and pairs==expected()[k] and set(tags)==ALL,
         "non-exact HealthHeal terminal/phase")

def classify(sites):
    got = {}
    for s,tags in sites.items():
        k = typed(s)
        cap = CALLEE if k[0]==SIM else "anti_vs_sim::"+CALLEE if k[0]==APP else None
        if cap is not None and k[8]==cap and k[6] in ("borrow","borrow-mut") and any(x.startswith("N") for x in tags):
            need(k not in got, "duplicate real HealthHeal typed key")
            got[k] = s
    need(len(got)==23 and set(got)==set(BOUNDARY), "not the exact paired 23 typed owner/slot keys")
    lines = []
    for k,s in got.items():
        tags = sorted(sites[s])
        need(tuple(tags)==BOUNDARY[k][1], "exact paired profile membership drift")
        lines.append("\t".join([*map(str,k),",".join(tags)])+"\n")
    need(h("".join(sorted(lines)).encode())==KEYS_SHA, "paired 23-profile anti-join hash")
    return got

def exact_edges(sites):
    found = set()
    for s,tags in sites.items():
        k = typed(s)
        name = (k[0],k[1],k[3],k[4],k[8])
        if name in EDGE_LOOKUP:
            need(name not in found and (k,tuple(sorted(tags)))==EDGE_LOOKUP[name],
                 "stale/duplicate typed caller, exact selected-slot parent or profile")
            found.add(name)
    need(found==set(EDGE_LOOKUP),"missing exact typed caller/selected-slot parent")
    need(all(i in EDGES for r in PROPOSAL.values() for i in r["edges"]),"unbound selected-slot route")

def anti_join(observed,pending,linked,previous):
    need("boss_reward_health" in previous and "health_alive_group" in previous
         and KIND not in previous, "missing scoped prior evidence or recursive HealthHeal")
    for k,s in observed.items():
        state,_,old = BOUNDARY[k]
        prior = {(kind,p,d) for kind,group in previous.items() for p,d in group.get(s,())}
        need(pending.get(s)=="borrow-mut" and not linked.get(s),
             "selected/known receiver not an untouched archival borrow-mut")
        need(prior==set(old), "selected/known receiver overlaps prior scoped evidence or old funding absent")
        need((k in PROPOSAL)==(state=="READY_SCOPED_REVIEW"), "cannot promote old/HOLD receiver")

def render():
    o = StringIO(newline="")
    w = csv.writer(o,delimiter="\t",lineterminator="\n")
    w.writerow(("target","source","body","line","column","expanded","mode","receiver_place","callee","phase","owner",
                "read_role","write_role","ordered_terminal_access","same_physical_health","guard","epoch",
                "slot","excluded_paths","typed_edges","source_line_sha256"))
    for k,r in sorted(PROPOSAL.items()):
        w.writerow((*k,r["phase"],r["owner"],r["read_role"],r["write_role"],"R current; R max; W current",
                    r["physical"],r["guard"],r["epoch"],r["same_row"],r["excluded"],",".join(r["edges"]),r["source_line_sha"]))
    return o.getvalue()

def resolve(*,sites,pending,units,tags,blobs,registry,phases,resources,owners,data,linked,previous):
    unit_check(units,tags)
    exact_sources(blobs)
    registry_check(registry,phases,resources,owners,data)
    observed = classify(sites)
    exact_edges(sites)
    anti_join(observed,pending,linked,previous)
    out = {observed[k]:p for k,p in expected().items()}
    for site,links in out.items():
        require_binding(site,links,sites[site])
    need(len(out)==7, "only seven approved HealthHeal receiver positions")
    return render(),out

