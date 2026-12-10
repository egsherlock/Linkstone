//! The test kit's own tests: the guard, the builders, fault injection, fakes, snapshots.

use std::sync::Arc;

use linkstone_core::platform::{Clock, Fs, LinkOps, Node, PlatformErrorKind, ProcessProbe};
use linkstone_testkit::tree::{mkdir, write};
use linkstone_testkit::{
    ACCOUNT_FILES, ADDON_FILES, FakeClock, FakeInstall, FakeProcesses, Fault, FaultyPlatform,
    Snapshot, TestDir, Trigger, catch_crash, ops,
};

#[test]
fn test_dirs_live_under_the_system_temp_folder() {
    let t = TestDir::new();
    let temp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    assert!(std::fs::canonicalize(t.path()).unwrap().starts_with(temp));
    assert!(
        t.path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("linkstone-test-")
    );
}

#[test]
#[should_panic(expected = "not inside the test folder")]
fn the_guard_refuses_a_path_outside() {
    let t = TestDir::new();
    let other = TestDir::new();
    t.guard().check(&other.path().join("x"));
}

#[test]
#[should_panic(expected = "contains . or ..")]
fn the_guard_refuses_dot_dot() {
    let t = TestDir::new();
    t.guard()
        .check(&t.path().join("a").join("..").join("..").join("x"));
}

#[test]
#[should_panic(expected = "not inside the test folder")]
fn builders_refuse_paths_outside() {
    let t = TestDir::new();
    let other = TestDir::new();
    mkdir(t.guard(), &other.path().join("nope"));
}

#[cfg(windows)]
#[test]
#[should_panic(expected = "outside the test folder")]
fn the_guard_refuses_a_path_through_a_link_that_leads_out() {
    let t = TestDir::new();
    let other = TestDir::new();
    let outside = other.path().join("target");
    std::fs::create_dir(&outside).unwrap();
    // Made by hand: the kit would refuse to make this link at all.
    let link = t.path().join("link");
    std::fs::create_dir(&link).unwrap();
    linkstone_testkit::raw::set_mount_point(
        &link,
        &linkstone_testkit::raw::nt_target(&outside),
        &[],
    )
    .unwrap();
    t.guard().check(&link.join("file"));
}

#[test]
#[should_panic(expected = "not inside the test folder")]
fn links_to_outside_cannot_be_made() {
    let t = TestDir::new();
    let other = TestDir::new();
    linkstone_testkit::tree::junction(t.guard(), &t.path().join("l"), other.path());
}

#[test]
fn a_fake_install_has_the_expected_shape() {
    let install = FakeInstall::new();
    assert!(install.root().ends_with("World of Warcraft"));
    let v = install.version("_retail_", "wow", "Wow.exe");
    assert!(v.path().join("Wow.exe").exists());
    assert!(v.path().join(".flavor.info").exists());
    assert!(
        v.accounts_dir()
            .join("SavedVariables")
            .join("Blizzard_Console.lua")
            .exists()
    );
    let a = v.add_account("123456789#1");
    for f in ACCOUNT_FILES {
        assert!(a.path().join(f).exists(), "{f}");
    }
    for f in ADDON_FILES {
        assert!(a.settings().join(f).exists(), "{f}");
    }
    let c = a.add_character("Silvermoon", "Brannoch");
    assert!(c.join("bindings-cache.wtf").exists());
    assert!(c.join("SavedVariables").join("Details.lua").exists());
}

#[test]
fn odd_account_names_are_built_exactly() {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut names: Vec<std::ffi::OsString> = vec![
        "123456789#1".into(),
        "WOWACCOUNT".into(),
        "name with spaces#2".into(),
        "Ågård#3".into(),
        "trailing dot.".into(),
        "trailing space ".into(),
    ];
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        names.push(std::ffi::OsString::from_wide(&[0x31, 0x23, 0xD800]));
    }
    for name in &names {
        v.add_account(name);
    }
    let n = linkstone_core::platform::Native::default();
    let listed: Vec<_> = n
        .read_dir(&v.accounts_dir())
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .collect();
    for name in &names {
        assert!(listed.contains(name), "{name:?} missing from {listed:?}");
        assert_eq!(
            n.read_dir(&v.accounts_dir().join(name).join("SavedVariables"))
                .unwrap()
                .len(),
            ADDON_FILES.len()
        );
    }
}

#[test]
fn every_situation_builds() {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("1#1");
    let n = linkstone_core::platform::Native::default();
    let shared = v.shared_account("1#2", &main);
    assert!(matches!(
        n.inspect(&shared.settings()).unwrap(),
        Node::DirLink(_)
    ));
    let old = v.old_tool_shared_account("1#3", &main, "20240101");
    assert!(
        old.path()
            .join("SavedVariables_backup_20240101")
            .join("WeakAuras.lua")
            .exists()
    );
    let ro = v.read_only_shared_account("1#4", &main);
    // A read-only link object exists only on Windows (PM-03); on Unix the same fixture
    // is an ordinary link.
    assert!(matches!(
        n.inspect(&ro.settings()).unwrap(),
        Node::DirLink(l) if l.attributes.read_only == cfg!(windows)
    ));
    let broken = v.broken_link_account("1#5");
    assert!(
        matches!(n.inspect(&broken.settings()).unwrap(), Node::DirLink(l) if l.resolves_to.is_err())
    );
    let (outside, store) = v.outside_shared_account("1#6");
    assert!(store.starts_with(install.elsewhere()));
    assert!(matches!(
        n.inspect(&outside.settings()).unwrap(),
        Node::DirLink(_)
    ));
    let folder = v.account_folder_link("1#7", &main);
    assert!(matches!(
        n.inspect(folder.path()).unwrap(),
        Node::DirLink(_)
    ));
    let stray = v.stray_file_account("1#8");
    assert!(matches!(
        n.inspect(&stray.settings()).unwrap(),
        Node::File { .. }
    ));
    let empty = v.empty_settings_account("1#9");
    assert_eq!(n.read_dir(&empty.settings()).unwrap().len(), 0);
    v.self_link_account("1#10");
    v.loop_accounts("1#11", "1#12");
    v.link_to_file_account("1#13");
    // A read-only link must not stop the temp folder from being cleaned up: checked by
    // this test's TestDir dropping without a leftover (see the report for how).
}

#[test]
fn snapshots_see_links_and_find_lost_content() {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("1#1");
    v.shared_account("1#2", &main);
    let before = Snapshot::take(v.path());
    let link_key = std::path::Path::new("WTF")
        .join("Account")
        .join("1#2")
        .join("SavedVariables");
    assert!(matches!(
        before.entries.get(&link_key),
        Some(linkstone_testkit::Entry::Link { .. })
    ));
    // Nothing under the link was recorded (never followed).
    assert!(!before.entries.contains_key(&link_key.join("WeakAuras.lua")));
    assert!(before.diff(&before).is_empty());

    write(
        install.guard(),
        &main.settings().join("WeakAuras.lua"),
        b"changed",
    );
    let after = Snapshot::take(v.path());
    assert_eq!(before.lost_in(&after).len(), 1);
    assert_eq!(before.diff(&after).len(), 1);
}

#[test]
fn fault_injection_counts_fails_and_crashes() {
    let t = TestDir::new();
    let faulty = Arc::new(FaultyPlatform::native());
    let a = t.join("a");
    let b = t.join("b");

    // Counting.
    faulty.create_dir(&a).unwrap();
    faulty.write_new_file(&a.join("f"), b"x").unwrap();
    assert_eq!(faulty.calls(), 2);
    assert_eq!(faulty.log()[1].op, ops::WRITE_NEW_FILE);

    // Fail at the Nth call: nothing happens on disk.
    faulty.inject_at(3, Fault::disk_full());
    let e = faulty.create_dir(&b).unwrap_err();
    assert_eq!(e.kind, PlatformErrorKind::DiskFull);
    assert!(!b.exists());

    // Crash before a named call: nothing happens.
    faulty.inject_named(ops::MOVE_EXCLUSIVE, 1, Fault::Crash);
    let c = catch_crash(|| faulty.move_exclusive(&a, &b)).unwrap_err();
    assert_eq!((c.op, c.after), (ops::MOVE_EXCLUSIVE, false));
    assert!(a.exists() && !b.exists());

    // Crash after: the call happened, the caller never saw the result.
    faulty.inject_named(ops::MOVE_EXCLUSIVE, 2, Fault::CrashAfter);
    let c = catch_crash(|| faulty.move_exclusive(&a, &b)).unwrap_err();
    assert!(c.after);
    assert!(!a.exists() && b.exists());

    // Other panics are not swallowed.
    let other = std::panic::catch_unwind(|| catch_crash(|| panic!("real bug")));
    assert!(other.is_err());

    // Reset clears rules and counters.
    faulty.reset();
    assert_eq!(faulty.calls(), 0);
    faulty.inject(Trigger::Call(1), Fault::access_denied());
    assert!(faulty.read_dir(t.path()).is_err());
    assert!(faulty.read_dir(t.path()).is_ok());
}

#[test]
fn count_only_restricts_numbering_to_chosen_operations() {
    let t = TestDir::new();
    let faulty = Arc::new(FaultyPlatform::native());
    faulty.count_only(ops::MUTATING);
    faulty.read_dir(t.path()).unwrap();
    faulty.inspect(t.path()).unwrap();
    faulty.create_dir(&t.join("x")).unwrap();
    assert_eq!(faulty.calls(), 1);
    assert_eq!(faulty.log().len(), 3);
    assert_eq!(faulty.log()[2].n, 1);
}

#[test]
fn the_faulty_platform_plugs_into_platform() {
    let faulty = Arc::new(FaultyPlatform::native());
    let p = faulty.platform();
    let t = TestDir::new();
    p.fs.create_dir(&t.join("x")).unwrap();
    assert_eq!(faulty.calls(), 1);
    assert!(p.processes.running_processes().unwrap().is_empty());
    let _ = p.clock.now();
}

#[test]
fn fake_clock_and_processes() {
    let c = FakeClock::default();
    let t0 = c.now();
    c.advance_secs(60);
    assert_eq!(c.now().as_second() - t0.as_second(), 60);

    let p = FakeProcesses::new();
    assert!(p.running_processes().unwrap().is_empty());
    p.then(vec![FakeProcesses::process(
        std::path::Path::new("World of Warcraft")
            .join("_retail_")
            .join("Wow.exe"),
    )]);
    p.then_fail();
    p.set(vec![FakeProcesses::unreadable("Wow.exe")]);
    let first = p.running_processes().unwrap();
    assert_eq!(first[0].name, "Wow.exe");
    assert!(p.running_processes().is_err());
    assert_eq!(p.running_processes().unwrap()[0].exe, None);
    assert_eq!(p.queries(), 4);
}

#[test]
fn fake_wine_processes() {
    use linkstone_core::platform::processes::process_is_program;
    let word = r"C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe";
    let p = FakeProcesses::wine(
        "/usr/bin/wine64-preloader",
        Some(b"Wow.exe"),
        Some(word.as_bytes()),
    );
    assert_eq!(p.name, "wine64-preloader");
    assert_eq!(
        p.exe.as_deref(),
        Some(std::path::Path::new("/usr/bin/wine64-preloader"))
    );
    assert_eq!(p.short_name.as_deref(), Some(&b"Wow.exe"[..]));
    assert_eq!(p.command_words, vec![word.as_bytes().to_vec()]);
    assert!(p.thread_names.is_empty());
    assert!(process_is_program(&p, &["Wow.exe"]));
    assert!(!process_is_program(&p, &["WowClassic.exe"]));

    // The short name is cut to 15 bytes, as the kernel cuts it.
    let long = FakeProcesses::wine_program(r"C:\Games\WowClassicXY.exe");
    assert_eq!(long.short_name.as_deref(), Some(&b"WowClassicXY.ex"[..]));
    assert!(process_is_program(&long, &["WowClassicXY.exe"]));

    let hidden = FakeProcesses::unreadable_wine(Some(b"Wow.exe"), None);
    assert_eq!(hidden.exe, None);
    assert_eq!(hidden.name, "Wow.exe");
    assert!(process_is_program(&hidden, &["Wow.exe"]));

    // L5-1: the loader as the first word, the program later.
    let first = FakeProcesses::wine_loader_first(word);
    assert_eq!(first.command_words[2], word.as_bytes());
    assert_ne!(first.command_words[0], word.as_bytes());
    assert!(process_is_program(&first, &["Wow.exe"]));
    assert!(!process_is_program(&first, &["WowClassic.exe"]));
    // L5-1: a renamed main thread, the program's name only on another thread.
    let renamed = FakeProcesses::wine_renamed_main_thread(b"MainThrd", b"Wow.exe");
    assert_eq!(renamed.short_name.as_deref(), Some(&b"MainThrd"[..]));
    assert!(renamed.thread_names.iter().any(|t| t == b"Wow.exe"));
    assert!(process_is_program(&renamed, &["Wow.exe"]));
    assert!(!process_is_program(&renamed, &["WowClassic.exe"]));

    // The old constructors carry none of the Linux fields.
    let plain = FakeProcesses::process("/x/Wow.exe");
    assert_eq!(
        (plain.short_name, plain.thread_names, plain.command_words),
        (None, vec![], vec![])
    );
    let unreadable = FakeProcesses::unreadable("Wow.exe");
    assert_eq!(
        (
            unreadable.short_name,
            unreadable.thread_names,
            unreadable.command_words
        ),
        (None, vec![], vec![])
    );
}

#[cfg(unix)]
mod wine {
    use std::path::{Path, PathBuf};

    use linkstone_testkit::WinePrefix;

    fn link_text(p: &Path) -> PathBuf {
        std::fs::read_link(p).unwrap()
    }

    #[test]
    fn a_default_prefix_has_wines_shape() {
        let w = WinePrefix::new();
        let prefix = w.prefix();
        assert_eq!(prefix.file_name().unwrap(), "prefix");
        assert!(prefix.starts_with(w.test_dir().path()));
        for reg in ["system.reg", "user.reg", "userdef.reg"] {
            assert!(prefix.join(reg).is_file(), "{reg}");
        }
        assert!(w.drive_c().join("windows").is_dir());
        // c: is relative, as Wine makes it, and leads to drive_c.
        let c = w.dosdevices().join("c:");
        assert_eq!(link_text(&c), PathBuf::from("../drive_c"));
        assert_eq!(
            std::fs::canonicalize(&c).unwrap(),
            std::fs::canonicalize(w.drive_c()).unwrap()
        );
        // z: is the root, as Wine makes it.
        assert_eq!(link_text(&w.dosdevices().join("z:")), PathBuf::from("/"));
        // Battle.net's folder, empty.
        let agent = w.agent_dir();
        assert_eq!(
            agent,
            w.drive_c()
                .join("ProgramData")
                .join("Battle.net")
                .join("Agent")
        );
        assert_eq!(std::fs::read_dir(agent).unwrap().count(), 0);
        // The install, built with the usual pieces.
        assert_eq!(
            w.install_root(),
            w.drive_c()
                .join("Program Files (x86)")
                .join("World of Warcraft")
        );
        assert!(w.install_root().join(".build.info").is_file());
        assert_eq!(
            w.install_windows_path(),
            "C:/Program Files (x86)/World of Warcraft"
        );
        let retail = w.install().version("_retail_", "wow", "Wow.exe");
        let main = retail.add_account("1#1");
        let alt = retail.shared_account("1#2", &main);
        assert!(retail.path().join("Wow.exe").is_file());
        assert!(
            std::fs::symlink_metadata(alt.settings())
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(w.second_drive(), None);
        let db = w.write_product_db(b"fake");
        assert_eq!(std::fs::read(db).unwrap(), b"fake");
    }

    #[test]
    fn odd_letter_case_and_a_second_drive() {
        let w = WinePrefix::builder()
            .program_files_name("Program files (x86)")
            .game_folder_name("world of warcraft")
            .second_drive('d')
            .build();
        assert_eq!(
            w.install_root(),
            w.drive_c()
                .join("Program files (x86)")
                .join("world of warcraft")
        );
        assert_eq!(
            w.install_windows_path(),
            "C:/Program files (x86)/world of warcraft"
        );
        let (letter, root) = w.second_drive().unwrap();
        assert_eq!(letter, 'd');
        assert!(root.starts_with(w.test_dir().path()));
        let d = w.dosdevices().join("d:");
        assert_eq!(link_text(&d), root);
        assert!(root.is_dir());
    }

    #[test]
    fn the_game_on_a_second_drive() {
        let w = WinePrefix::builder()
            .second_drive('e')
            .install_on_second_drive()
            .without_z_drive()
            .build();
        let (_, root) = w.second_drive().unwrap();
        assert_eq!(
            w.install_root(),
            root.join("Games").join("World of Warcraft")
        );
        assert_eq!(w.install_windows_path(), "E:/Games/World of Warcraft");
        assert!(std::fs::symlink_metadata(w.dosdevices().join("z:")).is_err());
        assert!(!w.drive_c().join("Program Files (x86)").exists());
    }

    #[test]
    #[should_panic(expected = "outside the test folder")]
    fn nothing_can_be_built_through_the_z_drive() {
        let w = WinePrefix::new();
        let through = w.dosdevices().join("z:").join("tmp").join("x");
        w.guard().check(&through);
    }
}
