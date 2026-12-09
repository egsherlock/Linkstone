//! The `--fake` source: a fake install shaped like the real case, in its own temp folder.
//!
//! Retail, nine accounts: an old-style named account is the main with a large addon
//! settings folder (500 files, 120 MB); the eight others are already linked to it by an
//! old tool (one with the old tool's backup folder beside the link). Two of them have
//! character folders and their own keybind and macro files; one belongs to a second
//! Battle.net number; one more has an old-style name. The shape that exposed the
//! rehearsal's Finding A: the old tool had copied the main's keybinds file to the six
//! plain linked accounts, so it is byte-identical to the main's before Linkstone ever
//! runs, while their macros and HUD layout files differ slightly; each also has `*.old`
//! files beside them. The main has over 3,000 small files under its character folders,
//! so listing costs are realistic. Classic Era, two unlinked accounts with their own
//! addon settings (1 MB and 50 MB). Names carry `#`, spaces, apostrophes, accented and
//! non-Latin letters.

use linkstone_testkit::tree::{junction, mkdir, write};
use linkstone_testkit::{Account, FakeInstall, Version};

const MIB: usize = 1 << 20;

/// Deterministic bytes that do not compress (xorshift), so sizes and hashes are real.
fn bytes(seed: u64, len: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.extend_from_slice(&x.to_le_bytes());
    }
    out.truncate(len);
    out
}

/// Names that must survive copying exactly.
const ODD_NAMES: &[&str] = &[
    "Addon #7 (copy).lua",
    "Zoë's Tracker.lua",
    "Гильдия банк.lua",
    "日本語メモ.lua",
    "Ünïcödé O'Brien.lua",
];

/// A settings folder of `files` files and `total` bytes: five large ones (or fewer), the
/// rest even, the odd names first.
fn fill_settings(account: &Account, seed: u64, files: usize, total: usize, big: usize) {
    let big_size = (total / 3 * 2).checked_div(big).unwrap_or(0);
    let rest = files - big;
    let small = (total - big_size * big) / rest.max(1);
    for i in 0..files {
        let name = match ODD_NAMES.get(i) {
            Some(n) => (*n).to_string(),
            None => format!("Addon{i:03}.lua"),
        };
        let len = if i >= files - big { big_size } else { small };
        account.write_setting(&name, &bytes(seed * 1000 + i as u64, len));
    }
}

/// The main's keybinds, macros and HUD layout, as a game writes them.
const MAIN_BINDS: &[u8] =
    b"BINDINGMODE 0\r\nbind W MOVEFORWARD\r\nbind S MOVEBACKWARD\r\nbind 1 ACTIONBUTTON1\r\n";
const MAIN_MACROS: &[u8] =
    b"MACRO 16777217 \"Charge\" INV_Misc_QuestionMark\r\n/cast Charge\r\nEND\r\n";
/// The main's account settings: camera and nameplate choices among flags that belong to
/// this licence alone.
const MAIN_CONFIG: &[u8] = b"SET cameraDistanceMaxZoomFactor \"2.6\"\r\nSET seenRegionalChatDisabled \"0\"\r\nSET nameplateShowAll \"1\"\r\nSET flaggedTutorials \"v##A\"\r\nSET cameraSmoothStyle \"0\"\r\n";
const MAIN_LAYOUT: &[u8] = b"{\"layouts\":[{\"name\":\"Main\",\"systems\":[1,2,3]}]}\r\n";

/// A linked account the way the old tool left it: the files the game writes for any
/// account, the main's keybinds copied byte for byte, macros and a HUD layout that differ
/// slightly, the old tool's `*.old` copies beside them, and a junction to the main's
/// settings.
fn plain_linked(v: &Version, name: &str, main: &Account) -> Account {
    let a = v.add_empty_account(name);
    a.write("cache.md5", format!("{name} cache\n").as_bytes());
    a.write("config-cache.wtf", b"SET lastCharacterIndex \"0\"\n");
    a.write("bindings-cache.wtf", MAIN_BINDS);
    let mut macros = MAIN_MACROS.to_vec();
    macros.extend_from_slice(b"MACRO 2 \"Alt\" Spell_Nature_Bloodlust\r\nEND\r\n");
    a.write("macros-cache.txt", &macros);
    let mut layout = MAIN_LAYOUT.to_vec();
    layout.extend_from_slice(b" ");
    a.write("edit-mode-cache-account.txt", &layout);
    a.write("bindings-cache.wtf.old", b"BINDINGMODE 0\r\n");
    a.write("macros-cache.txt.old", b"MACRO 1 \"Old\"\r\nEND\r\n");
    junction(v.guard(), &a.settings(), &main.settings());
    a
}

pub fn build() -> FakeInstall {
    let install = FakeInstall::new();
    let g = install.guard().clone();
    write(
        &g,
        &install.root().join(".build.info"),
        b"Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0|Product!STRING:0\n\
          eu|1|0123|4567|12.1.7.71319|wow\n\
          eu|1|89ab|cdef|1.15.8.71000|wow_classic_era\n",
    );

    // Retail.
    let v = install.version("_retail_", "wow", "Wow.exe");
    write(
        &g,
        &v.path().join("WTF").join("Config.wtf"),
        b"SET portal \"EU\"\nSET accountList \"!OLDMAIN|WoW2|WoW3|WoW4|WoW5|WoW6|WoW7|\"\n",
    );
    let main = v.add_account_without_settings("OLDMAIN");
    mkdir(&g, &main.settings());
    fill_settings(&main, 1, 500, 120 * MIB, 5);
    main.write("bindings-cache.wtf", MAIN_BINDS);
    main.write("macros-cache.txt", MAIN_MACROS);
    main.write("edit-mode-cache-account.txt", MAIN_LAYOUT);
    main.write("config-cache.wtf", MAIN_CONFIG);
    let c = main.add_character("Argent Dawn", "Zoë");
    write(&g, &c.join("notes #1 'draft'.txt"), b"keep me\n");
    let mut characters = vec![c];
    characters.push(main.add_character("Kel'Thuzad", "Brann"));
    characters.push(main.add_character("Гордунни", "Алёна"));
    for name in ["Eira", "Tomas", "Kaito"] {
        characters.push(main.add_character("Silvermoon", name));
    }
    // Over 3,000 small per-character addon files, as a long-played main has.
    for (ci, ch) in characters.iter().enumerate() {
        let sv = ch.join("SavedVariables");
        for i in 0..520 {
            write(
                &g,
                &sv.join(format!("Addon{i:03}.lua")),
                &bytes(10_000 + (ci * 1000 + i) as u64, 64 + (i % 7) * 16),
            );
        }
    }

    let two = v.old_tool_shared_account("111111111#2", &main, "20240101_120000");
    two.add_character("Argent Dawn", "Ælfric");
    let three = v.shared_account("111111111#3", &main);
    three.add_character("Twisting Nether", "Ìñigo");
    three.add_character("Twisting Nether", "Øystein");
    for n in 4..=7 {
        plain_linked(&v, &format!("111111111#{n}"), &main);
    }
    plain_linked(&v, "222222222#1", &main);
    plain_linked(&v, "OLDALT", &main);

    // Classic Era.
    let e = install.version("_classic_era_", "wow_classic_era", "WowClassic.exe");
    let one = e.add_account("111111111#1");
    fill_settings(&one, 2, 40, MIB, 0);
    one.add_character("Firemaw", "Þórr");
    let other = e.add_account("111111111#2");
    fill_settings(&other, 3, 200, 50 * MIB, 2);
    other.add_character("Firemaw", "Saoirse");
    other.add_character("Golemagg", "Dāvis");
    install
}
