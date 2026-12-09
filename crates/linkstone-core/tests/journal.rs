//! The journal (I-4, I-6, CR-02, CR-03, CR-05, CR-06, CR-07; test list item 13 and the
//! lock half of item 14).

use std::sync::Arc;

use linkstone_core::CoreError;
use linkstone_core::journal::{self, Health, Journal, Phase, steps};
use linkstone_core::model::{EncodedPath, OpId};
use linkstone_core::platform::{Fs, Native};
use linkstone_testkit::{FakeClock, Fault, FaultyPlatform, TestDir, catch_crash, ops};
use proptest::prelude::*;
use serde_json::json;

fn native() -> Arc<dyn Fs> {
    Arc::new(Native::default())
}

fn clock() -> Arc<FakeClock> {
    Arc::new(FakeClock::default())
}

fn dir() -> TestDir {
    TestDir::new()
}

#[test]
fn round_trip_and_sequence_order() {
    let t = dir();
    let op = OpId::new();
    {
        let (j, contents) = Journal::open(native(), clock(), t.path()).unwrap();
        assert!(contents.missing);
        let unit = Some(EncodedPath::new("123456789#2"));
        assert_eq!(
            j.intent(op, unit.clone(), "S1", json!({"rp": "x"}))
                .unwrap(),
            1
        );
        assert_eq!(j.done(op, unit.clone(), "S1", json!({})).unwrap(), 2);
        assert_eq!(j.intent(op, unit, "S2", json!({"n": 1})).unwrap(), 3);
    }
    let c = journal::read(native().as_ref(), &t.path().join(journal::JOURNAL_FILE)).unwrap();
    assert_eq!(c.health, Health::Healthy);
    assert_eq!(c.records.len(), 3);
    assert_eq!(
        c.records.iter().map(|r| r.seq).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert_eq!(c.records[0].phase, Phase::Intent);
    assert_eq!(c.records[1].phase, Phase::Done);
    assert_eq!(c.records[2].data, json!({"n": 1}));
    assert_eq!(c.unfinished_ops(), vec![op]);

    // Reopening continues the sequence; a commit finishes the operation.
    let (j, _) = Journal::open(native(), clock(), t.path()).unwrap();
    assert_eq!(j.done(op, None, steps::COMMIT, json!({})).unwrap(), 4);
    let c = journal::read(native().as_ref(), j.path()).unwrap();
    assert!(c.unfinished_ops().is_empty());
}

#[test]
fn order_comes_from_seq_not_time() {
    // CR-06: a clock that jumps back does not reorder anything.
    let t = dir();
    let c = clock();
    let (j, _) = Journal::open(native(), c.clone(), t.path()).unwrap();
    let op = OpId::new();
    j.intent(op, None, "a", json!({})).unwrap();
    c.advance_secs(-86_400);
    j.intent(op, None, "b", json!({})).unwrap();
    let r = journal::read(native().as_ref(), j.path()).unwrap();
    assert_eq!(r.records[1].step, "b");
    assert!(r.records[1].ts < r.records[0].ts);
    assert_eq!(r.health, Health::Healthy);
}

#[test]
fn unit_names_are_kept_losslessly() {
    let t = dir();
    let (j, _) = Journal::open(native(), clock(), t.path()).unwrap();
    #[cfg(windows)]
    let name = {
        use std::os::windows::ffi::OsStringExt;
        std::ffi::OsString::from_wide(&[0x31, 0x23, 0xD800, 0x20])
    };
    #[cfg(not(windows))]
    let name = std::ffi::OsString::from("1#2 ");
    j.intent(OpId::new(), Some(EncodedPath::new(&name)), "S1", json!({}))
        .unwrap();
    let r = journal::read(native().as_ref(), j.path()).unwrap();
    assert_eq!(
        r.records[0].unit.as_ref().unwrap().as_os_str(),
        name.as_os_str()
    );
}

fn write_raw(t: &TestDir, bytes: &[u8]) {
    native()
        .append_sync(&t.path().join(journal::JOURNAL_FILE), bytes)
        .unwrap();
}

fn two_good_records(t: &TestDir) {
    let (j, _) = Journal::open(native(), clock(), t.path()).unwrap();
    j.intent(OpId::new(), None, "S1", json!({})).unwrap();
    j.done(OpId::new(), None, "S1", json!({})).unwrap();
}

#[test]
fn a_torn_last_line_is_ignored_then_acknowledged() {
    // CR-02.
    for tail in [
        &b"{\"v\":1,\"seq\":3,\"op\":\"01"[..],
        &b"\0\0\0\0\0\0\0\0"[..],
        &b"{\"v\":1,\"seq\":3}\n"[..],
        &b"\n"[..],
    ] {
        let t = dir();
        two_good_records(&t);
        write_raw(&t, tail);
        let path = t.path().join(journal::JOURNAL_FILE);
        let c = journal::read(native().as_ref(), &path).unwrap();
        assert_eq!(c.health, Health::Healthy, "tail {tail:?}");
        assert_eq!(c.records.len(), 2);
        assert!(c.torn_tail.is_some());

        let (j, c) = Journal::open(native(), clock(), t.path()).unwrap();
        assert!(c.torn_tail.is_none(), "acknowledged on open");
        assert_eq!(c.records.last().unwrap().step, steps::TORN_TAIL);
        j.intent(OpId::new(), None, "S2", json!({})).unwrap();
        drop(j);
        let c = journal::read(native().as_ref(), &path).unwrap();
        assert_eq!(c.health, Health::Healthy, "tail {tail:?}");
        assert_eq!(c.records.len(), 4);
        assert_eq!(c.records.last().unwrap().seq, 4);
    }
}

#[test]
fn a_damaged_middle_line_means_safe_mode() {
    // CR-03.
    let t = dir();
    two_good_records(&t);
    write_raw(&t, b"garbage that is not json\n");
    let (j, _) = Journal::open(native(), clock(), t.path()).unwrap();
    // The open acknowledged the garbage as a torn tail; now damage something else.
    j.intent(OpId::new(), None, "S3", json!({})).unwrap();
    drop(j);
    let path = t.path().join(journal::JOURNAL_FILE);
    let mut bytes = native().read_file(&path).unwrap();
    let first_newline = bytes.iter().position(|&b| b == b'\n').unwrap();
    bytes[first_newline - 5] ^= 0x01; // flip a bit inside the first record's crc
    let t2 = dir();
    write_raw(&t2, &bytes);
    let c = journal::read(native().as_ref(), &t2.path().join(journal::JOURNAL_FILE)).unwrap();
    assert!(
        matches!(c.health, Health::Damaged { line: 1, .. }),
        "{:?}",
        c.health
    );
    assert!(matches!(
        Journal::open(native(), clock(), t2.path()).unwrap_err(),
        CoreError::HistoryDamaged { line: 1, .. }
    ));
}

#[test]
fn unacknowledged_garbage_before_a_good_record_means_safe_mode() {
    let t = dir();
    two_good_records(&t);
    write_raw(&t, b"not a record\n");
    // A record appended by something that did not acknowledge the garbage.
    let good = journal::encode_line(&journal::Record {
        v: 1,
        seq: 9,
        op: OpId::new(),
        unit: None,
        step: "S9".into(),
        phase: Phase::Intent,
        ts: "2026-12-09T12:00:00Z".into(),
        data: json!({}),
    })
    .unwrap();
    write_raw(&t, format!("{good}\n").as_bytes());
    let c = journal::read(native().as_ref(), &t.path().join(journal::JOURNAL_FILE)).unwrap();
    assert!(
        matches!(c.health, Health::Damaged { line: 3, .. }),
        "{:?}",
        c.health
    );
}

#[test]
fn a_sequence_that_does_not_increase_means_safe_mode() {
    let t = dir();
    two_good_records(&t);
    let path = t.path().join(journal::JOURNAL_FILE);
    let bytes = native().read_file(&path).unwrap();
    let first_line_end = bytes.iter().position(|&b| b == b'\n').unwrap() + 1;
    write_raw(&t, &bytes[..first_line_end]); // seq 1 again after seq 2
    let c = journal::read(native().as_ref(), &path).unwrap();
    assert!(
        matches!(c.health, Health::Damaged { line: 3, .. }),
        "{:?}",
        c.health
    );
}

#[test]
fn a_newer_schema_means_read_only() {
    // CR-07.
    let t = dir();
    two_good_records(&t);
    let newer = journal::encode_line(&journal::Record {
        v: journal::SCHEMA_VERSION + 1,
        seq: 3,
        op: OpId::new(),
        unit: None,
        step: "S1".into(),
        phase: Phase::Intent,
        ts: "2026-12-09T12:00:00Z".into(),
        data: json!({}),
    })
    .unwrap();
    write_raw(&t, format!("{newer}\n").as_bytes());
    let c = journal::read(native().as_ref(), &t.path().join(journal::JOURNAL_FILE)).unwrap();
    assert_eq!(c.health, Health::Newer { found: 2 });
    assert!(matches!(
        Journal::open(native(), clock(), t.path()).unwrap_err(),
        CoreError::NewerHistory { found: 2 }
    ));
}

#[test]
fn the_lock_refuses_a_second_writer_until_released() {
    // I-6, CR-05.
    let t = dir();
    let (first, _) = Journal::open(native(), clock(), t.path()).unwrap();
    assert!(matches!(
        Journal::open(native(), clock(), t.path()).unwrap_err(),
        CoreError::OtherWindow
    ));
    // Reading without the lock still works (look-only).
    journal::read(native().as_ref(), first.path()).unwrap();
    drop(first);
    Journal::open(native(), clock(), t.path()).unwrap();
}

#[test]
fn a_failed_append_changes_nothing_and_reports_it() {
    // I-4, FS-13: disk full on the journal append.
    let t = dir();
    two_good_records(&t);
    let path = t.path().join(journal::JOURNAL_FILE);
    let before = native().read_file(&path).unwrap();
    let faulty = Arc::new(FaultyPlatform::native());
    let (j, _) = Journal::open(faulty.clone(), clock(), t.path()).unwrap();
    faulty.inject_named(ops::APPEND_SYNC, 1, Fault::disk_full());
    let e = j.intent(OpId::new(), None, "S1", json!({})).unwrap_err();
    assert_eq!(e.code(), linkstone_core::ErrorCode::NotEnoughSpace);
    assert_eq!(native().read_file(&path).unwrap(), before);
    // The sequence number was not used up.
    assert_eq!(j.intent(OpId::new(), None, "S1", json!({})).unwrap(), 3);
}

#[test]
fn a_crash_at_any_journal_write_leaves_a_readable_journal() {
    // Crash enumeration over the journal's own writes: whatever was flushed is there,
    // nothing else, and the file always reads as healthy.
    let records = 5;
    for k in 1..=records {
        for after in [false, true] {
            let t = dir();
            let faulty = Arc::new(FaultyPlatform::native());
            faulty.count_only(&[ops::APPEND_SYNC]);
            let (j, _) = Journal::open(faulty.clone(), clock(), t.path()).unwrap();
            faulty.inject_at(
                k,
                if after {
                    Fault::CrashAfter
                } else {
                    Fault::Crash
                },
            );
            let result = catch_crash(|| {
                for i in 0..records {
                    j.intent(OpId::new(), None, &format!("S{i}"), json!({}))
                        .unwrap();
                }
            });
            let crash = result.unwrap_err();
            assert_eq!(crash.call, k);
            drop(j);
            let c =
                journal::read(native().as_ref(), &t.path().join(journal::JOURNAL_FILE)).unwrap();
            assert_eq!(c.health, Health::Healthy);
            let expected = if after { k } else { k - 1 };
            assert_eq!(c.records.len(), expected, "crash at {k}, after={after}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// CR-02 for any cut point in the last record, and CR-03 for any single damaged
    /// byte in an earlier one.
    #[test]
    fn torn_tails_are_ignored_and_middle_damage_is_caught(
        n in 2usize..8,
        cut_frac in 0.0f64..1.0,
        flip_line in 0usize..6,
        flip_frac in 0.0f64..1.0,
    ) {
        let mut lines: Vec<String> = Vec::new();
        for seq in 1..=n as u64 {
            lines.push(journal::encode_line(&journal::Record {
                v: 1, seq, op: OpId::new(), unit: Some(EncodedPath::new("1#1")),
                step: format!("S{seq}"), phase: Phase::Intent,
                ts: "2026-12-09T12:00:00Z".into(), data: json!({"k": seq}),
            }).unwrap());
        }
        // Torn: the last line cut anywhere before its end.
        let mut bytes: Vec<u8> = Vec::new();
        for l in &lines[..n - 1] {
            bytes.extend_from_slice(l.as_bytes());
            bytes.push(b'\n');
        }
        let last = lines[n - 1].as_bytes();
        let cut = ((last.len() - 1) as f64 * cut_frac) as usize;
        bytes.extend_from_slice(&last[..cut]);
        let c = journal::parse(&bytes);
        prop_assert_eq!(c.health, Health::Healthy);
        prop_assert_eq!(c.records.len(), n - 1);

        // Damaged: one byte of an earlier line changed.
        let target = flip_line % (n - 1);
        let mut damaged: Vec<u8> = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            let mut b = l.as_bytes().to_vec();
            if i == target {
                let at = ((b.len() - 1) as f64 * flip_frac) as usize;
                b[at] = if b[at] == b'7' { b'8' } else { b'7' };
            }
            damaged.extend_from_slice(&b);
            damaged.push(b'\n');
        }
        let c = journal::parse(&damaged);
        let is_damaged = matches!(c.health, Health::Damaged { .. });
        prop_assert!(is_damaged, "{:?}", c.health);
    }
}
