//! Rehearsal: proves Linkstone's engine on a faithful copy of a World of Warcraft settings
//! folder, never touching the original (REVIEW-ENGINE section 6: "one supervised run on a
//! copy of a real WTF folder on the same drive, with the game closed").
//!
//! ```text
//! cargo run --release -p linkstone-scan --example rehearsal -- --fake   a fake source
//! cargo run --release -p linkstone-scan --example rehearsal             the real install
//! ```
//!
//! It takes no path and reads no path from the environment. The real install is found
//! the way the app finds it (Battle.net's `product.db` in the default places); `--fake`
//! builds its own source in a temp folder.
//!
//! **The source is read-only by construction.** Every source path is reached only through
//! the `SourceRead` interface in `rehearsal/source.rs` (list a folder, read a path's
//! facts, inspect a link, open a file for reading with full sharing): no handle with
//! write, delete or write-attribute access to a source path exists anywhere in this
//! program, nothing is locked, and detection reads the source through a platform whose
//! every changing call is refused and counted. No program is launched and there is no
//! recursive delete here; the only removal of a tree is the test kit's own cleanup of the
//! temp folder it made.
//!
//! **Every change lands in one fresh temp folder.** The replica is built, and every step
//! runs, through a platform that passes each path it would change through the test kit's
//! guard first: a path outside the temp folder panics (and the release profile aborts)
//! before anything happens.
//!
//! Steps 1-6 and their checks are described in `rehearsal/steps.rs` and below. The report
//! is anonymised like `scan_summary`: no character names, account folder names,
//! Battle.net numbers or paths.

#[path = "rehearsal/crash.rs"]
mod crash;
#[path = "rehearsal/fixture.rs"]
mod fixture;
#[path = "rehearsal/replica.rs"]
mod replica;
#[path = "rehearsal/source.rs"]
mod source;
#[path = "rehearsal/steps.rs"]
mod steps;

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use jiff::Timestamp;
use linkstone_core::platform::Node;
use linkstone_scan::detect::{SettingsTree, default_product_db_paths};
use linkstone_scan::{Locations, ScanOptions, scan};

use crate::replica::Replica;
use crate::source::{Listing, ReadOnlySource, Refusals, SourceRead};
use crate::steps::VersionRun;

/// One source version and what was learned about it.
struct SourceVersion {
    label: String,
    folder: OsString,
    path: PathBuf,
    root: PathBuf,
    exe_names: Vec<OsString>,
    listing: Listing,
    listed_secs: f64,
    accounts: usize,
    replica_ok: bool,
    replica_line: String,
    replica_problems: Vec<String>,
}

fn mb(b: u64) -> String {
    format!("{:.1} MB", b as f64 / 1_048_576.0)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let fake = match args.as_slice() {
        [] => false,
        [a] if a == "--fake" => true,
        _ => {
            eprintln!("usage: rehearsal [--fake]   (no paths are taken)");
            return ExitCode::from(2);
        }
    };
    let started = Instant::now();
    let mut failed = false;

    println!(
        "Linkstone rehearsal ({}), anonymised",
        if fake {
            "fake source built in a temp folder"
        } else {
            "the real install, read-only"
        }
    );

    // -----------------------------------------------------------------------------------
    // 1. Source, read-only.
    let fake_install = fake.then(|| {
        let t = Instant::now();
        let f = fixture::build();
        println!("Fake source built in {:.1} s", t.elapsed().as_secs_f64());
        f
    });
    let refusals = Arc::new(Refusals::default());
    let ro = source::read_only_platform(refusals.clone());
    let locations = match &fake_install {
        Some(f) => Locations {
            product_dbs: Vec::new(),
            extra_roots: vec![f.root().to_path_buf()],
            preferences_dir: None,
        },
        None => Locations {
            product_dbs: default_product_db_paths(),
            extra_roots: Vec::new(),
            preferences_dir: None,
        },
    };
    let found = scan(&ro, &locations, &ScanOptions::new(Timestamp::now()));
    let reader = ReadOnlySource::new();
    let mut sources: Vec<SourceVersion> = Vec::new();
    let (mut old, mut unreadable) = (0, 0);
    for root in &found.roots {
        for v in &root.versions {
            if v.old_install {
                old += 1;
                continue;
            }
            if v.settings != SettingsTree::Present {
                unreadable += 1;
                continue;
            }
            let t = Instant::now();
            let listing = source::list_tree(&reader, &v.path.join("WTF"));
            sources.push(SourceVersion {
                label: format!("{} ({})", v.code.code(), v.folder_name.to_string_lossy()),
                folder: v.folder_name.clone(),
                path: v.path.clone(),
                root: root.path.clone(),
                exe_names: v
                    .exe_paths
                    .iter()
                    .filter(|p| p.parent() == Some(v.path.as_path()))
                    .filter_map(|p| p.file_name().map(|n| n.to_os_string()))
                    .collect(),
                listing,
                listed_secs: t.elapsed().as_secs_f64(),
                accounts: v.accounts.len(),
                replica_ok: false,
                replica_line: String::new(),
                replica_problems: Vec::new(),
            });
        }
    }
    println!(
        "\n1. Source: {} install roots, {} versions to rehearse, {} old installs skipped, {} without a readable settings tree",
        found.roots.len(),
        sources.len(),
        old,
        unreadable
    );
    for s in &sources {
        let (files, bytes) = s.listing.files();
        println!(
            "  {}: {} accounts; WTF has {} folders, {} files ({}), {} links, {} other, {} unreadable; listed and hashed in {:.1} s",
            s.label,
            s.accounts,
            s.listing.count("folder"),
            files,
            mb(bytes),
            s.listing.count("link"),
            s.listing.count("other"),
            s.listing.unreadable.len(),
            s.listed_secs
        );
        if !s.listing.unreadable.is_empty() {
            failed = true;
        }
    }
    if sources.is_empty() {
        println!("  nothing to rehearse");
        failed = true;
    }

    // -----------------------------------------------------------------------------------
    // 2. Replica, verified against the source listing.
    let mut replica = Replica::new();
    println!("\n2. Replica in one fresh temp folder (removed when the program ends)");
    let mut build_info_copied: Option<PathBuf> = None;
    let mut seen_folders: BTreeSet<OsString> = BTreeSet::new();
    for s in &mut sources {
        if !seen_folders.insert(s.folder.clone()) {
            s.replica_line = "skipped: a version folder of the same name from another install root was already copied".into();
            continue;
        }
        if build_info_copied.is_none() {
            let bi = s.root.join(".build.info");
            if matches!(reader.inspect(&bi), Ok(Node::File { .. })) {
                match replica.copy_small(&reader, &bi, &replica.root.join(".build.info")) {
                    Ok(()) => build_info_copied = Some(s.root.clone()),
                    Err(e) => println!("  the install's build file could not be copied: {e}"),
                }
            }
        }
        let t = Instant::now();
        let built = replica.build_version(&reader, &s.path, &s.folder, &s.listing, &s.exe_names);
        let stats = match built {
            Ok(st) => st,
            Err(e) => {
                s.replica_line = format!("could not be built: {e}");
                failed = true;
                continue;
            }
        };
        let build_secs = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let replica_version = replica.root.join(&s.folder);
        let copy = source::list_tree(&reader, &replica_version.join("WTF"));
        s.replica_problems = replica::verify(
            &s.listing,
            &copy,
            &stats.shapes,
            &replica_version,
            &replica.dir.path().join("Stand-ins"),
            stats.links_kind_changed > 0,
        );
        s.replica_ok = s.replica_problems.is_empty();
        if !s.replica_ok {
            failed = true;
        }
        s.replica_line = format!(
            "{} folders, {} files ({}) copied in {:.1} s; links: {} inside the version re-pointed into the replica, {} outside it pointed at stand-ins, {} broken (kept broken), {} of another kind (made as junctions); {} other entries not copied; marker files {}, exe placeholders {}; verified in {:.1} s: {}",
            stats.folders,
            stats.files,
            mb(stats.bytes),
            build_secs,
            stats.links_inside,
            stats.links_stand_in,
            stats.links_broken,
            stats.links_kind_changed,
            stats.others_skipped,
            stats.marker_files,
            stats.exe_placeholders,
            t.elapsed().as_secs_f64(),
            if s.replica_ok {
                "identical (names, kinds, sizes, hashes, times, link shapes)"
            } else {
                "DIFFERENT"
            }
        );
    }
    println!(
        "  install build file copied: {}",
        if build_info_copied.is_some() {
            "yes"
        } else {
            "no"
        }
    );
    for s in &sources {
        println!("  {}: {}", s.label, s.replica_line);
        for p in &s.replica_problems {
            println!("    problem: {p}");
        }
    }

    // -----------------------------------------------------------------------------------
    // 3. Rehearsal on the replica.
    println!("\n3. Rehearsal on the replica (game check: not running, except step i)");
    let mut summaries: Vec<String> = Vec::new();
    let mut surprises: Vec<String> = Vec::new();
    let mut walk_reads = 0usize;
    for s in sources.iter().filter(|s| s.replica_ok) {
        if s.accounts < 2 {
            println!("  {}: skipped, fewer than two accounts", s.label);
            continue;
        }
        let t = Instant::now();
        let mut run = VersionRun::new(&replica, s.folder.clone(), s.label.clone());
        run.run_all();
        println!("\n  {} ({} accounts)", run.label, run.accounts);
        let mut passed = 0;
        for step in &run.steps {
            if step.passed() {
                passed += 1;
            } else {
                failed = true;
            }
            println!(
                "    [{}] {} ({:.1} s)",
                if step.passed() { "PASS" } else { "FAIL" },
                step.name,
                step.secs
            );
            for f in &step.facts {
                println!("        {f}");
            }
            for p in &step.problems {
                println!("        PROBLEM: {p}");
            }
        }
        if run.steps.len() < steps::STEPS {
            failed = true;
        }
        walk_reads += run.ancestor_reads;
        surprises.extend(run.surprises.iter().map(|x| format!("{}: {x}", run.label)));
        summaries.push(format!(
            "{}: {} of {} steps passed in {:.1} s{}",
            run.label,
            passed,
            run.steps.len(),
            t.elapsed().as_secs_f64(),
            if run.steps.len() < steps::STEPS {
                " (stopped early)"
            } else {
                ""
            }
        ));
    }
    let outside_reads = replica.guarded.reads_outside() - walk_reads;

    // -----------------------------------------------------------------------------------
    // 4. Source again.
    println!("\n4. Source again");
    let mut source_unchanged = true;
    for s in &sources {
        let again = source::list_tree(&reader, &s.path.join("WTF"));
        let diffs = source::compare(&s.listing, &again);
        if diffs.is_empty() {
            println!(
                "  {}: source unchanged ({} entries compared)",
                s.label,
                again.entries.len()
            );
        } else {
            source_unchanged = false;
            println!(
                "  {}: SOURCE DIFFERS in {} entries: {}",
                s.label,
                diffs.len(),
                source::summarise(&diffs)
            );
        }
    }
    let refused = refusals.count();
    println!("  changing calls refused on the source platform: {refused}");
    println!(
        "  replica-platform reads refused outside the temp folder: {outside_reads} (plus {walk_reads} where the backup's ancestor walk met the fence and stopped)"
    );
    if !source_unchanged || refused > 0 || outside_reads > 0 {
        failed = true;
    }

    // -----------------------------------------------------------------------------------
    // 5. Summary.
    println!("\n5. Summary");
    for line in &summaries {
        println!("  {line}");
    }
    for s in &surprises {
        println!("  note: {s}");
    }
    println!(
        "  source: {}",
        if source_unchanged {
            "unchanged"
        } else {
            "CHANGED"
        }
    );
    println!(
        "  overall: {} in {:.1} s",
        if failed { "FAILED" } else { "PASSED" },
        started.elapsed().as_secs_f64()
    );

    // -----------------------------------------------------------------------------------
    // 6. Cleanup: the test kit removes its temp folders when they are dropped.
    drop(replica);
    drop(fake_install);
    println!(
        "\n6. The replica's temp folder was removed{}.",
        if fake {
            ", and so was the fake source's"
        } else {
            ""
        }
    );
    if failed {
        println!(
            "  A check failed. To keep the replica for inspection, this program would need a change \
             that keeps the test kit's temp folder instead of removing it (tempfile's keep); it \
             deliberately has no option for that, and takes no path."
        );
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use linkstone_core::platform::LinkKind;
    use linkstone_testkit::TestDir;
    use linkstone_testkit::tree::{mkdir, write};

    use std::path::Path;

    use super::*;

    /// A deliberately wrong write aimed outside the replica's temp folder, into a second
    /// temp folder standing in for the real install, panics before anything happens.
    #[test]
    fn writes_outside_the_replica_panic_and_change_nothing() {
        let real = TestDir::new();
        let wow = real.join("World of Warcraft");
        mkdir(real.guard(), &wow);
        let keep = wow.join("keep.txt");
        write(real.guard(), &keep, b"original");
        let replica = Replica::new();
        let p = replica.platform();
        let inside = replica.root.join("x");
        p.fs.create_dir(&inside).unwrap();
        write_file(&p, &inside.join("f.txt"));

        let attempts: Vec<(&str, Box<dyn Fn()>)> = vec![
            (
                "create a folder",
                Box::new(|| {
                    let _ = p.fs.create_dir(&wow.join("WTF"));
                }),
            ),
            (
                "write a new file",
                Box::new(|| {
                    let _ = p.fs.write_new_file(&wow.join("new.txt"), b"x");
                }),
            ),
            (
                "move a file out",
                Box::new(|| {
                    let _ =
                        p.fs.move_exclusive(&inside.join("f.txt"), &wow.join("f.txt"));
                }),
            ),
            (
                "replace a file there",
                Box::new(|| {
                    let _ = p.fs.replace_file(&inside.join("f.txt"), &keep);
                }),
            ),
            (
                "link to it",
                Box::new(|| {
                    let _ = p.links.create_dir_link(&inside.join("l"), &wow);
                }),
            ),
            (
                "re-create a link to it",
                Box::new(|| {
                    let mut t = OsString::from(r"\??\");
                    t.push(wow.as_os_str());
                    let _ =
                        p.links
                            .recreate_dir_link(&inside.join("l2"), LinkKind::Junction, &t, None);
                }),
            ),
            (
                "take a lock there",
                Box::new(|| {
                    let _ = p.fs.try_lock(&wow.join("lock"));
                }),
            ),
            (
                "a path with .. that leads out",
                Box::new(|| {
                    let sneaky = replica.root.join("..").join("..").join("escape");
                    let _ = p.fs.create_dir(&sneaky);
                }),
            ),
        ];
        for (what, f) in attempts {
            let r = catch_unwind(AssertUnwindSafe(f));
            assert!(r.is_err(), "{what}: did not panic");
        }
        assert_eq!(std::fs::read(&keep).unwrap(), b"original");
        let names: Vec<_> = std::fs::read_dir(&wow)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![OsString::from("keep.txt")]);
        assert!(matches!(
            p.links.inspect(&inside.join("l")),
            Ok(Node::Absent)
        ));
        // Reads outside are refused with an error, not followed.
        assert!(p.fs.read_file(&keep).is_err());
        assert_eq!(replica.guarded.reads_outside(), 1);
    }

    fn write_file(p: &linkstone_core::platform::Platform, at: &Path) {
        p.fs.write_new_file(at, b"inside").unwrap();
    }

    /// The platform detection gets for the source refuses every change.
    #[test]
    fn the_source_platform_refuses_every_change() {
        let real = TestDir::new();
        let dir = real.join("World of Warcraft");
        mkdir(real.guard(), &dir);
        let refusals = Arc::new(Refusals::default());
        let p = source::read_only_platform(refusals.clone());
        assert!(p.fs.create_dir(&dir.join("a")).is_err());
        assert!(p.fs.write_new_file(&dir.join("b"), b"x").is_err());
        assert!(p.fs.try_lock(&dir.join("lock")).is_err());
        assert!(p.links.create_dir_link(&dir.join("l"), &dir).is_err());
        assert_eq!(refusals.count(), 4);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    }
}
