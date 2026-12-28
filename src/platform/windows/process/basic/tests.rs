// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use super::super::{query, tool_help, with_fallback};
use crate::Activity;

// Idle, then the current process. Each record has six header words and one
// word for a NUL-terminated UTF-16 name. The counted length excludes the NUL.
const ROW_WORDS: usize = 7;
const ROW_BYTES: usize = ROW_WORDS * WORD_BYTES;
const FIXTURE_BYTES: usize = 2 * ROW_BYTES;
const NAME: usize = ROW_WORDS - 1;

fn lengths(length: u16, capacity: u16) -> u64 {
    (u64::from(capacity) << u16::BITS) | u64::from(length)
}

fn write_fixture(buffer: &mut [u64]) {
    let (idle, current) = buffer.split_at_mut(ROW_WORDS);
    idle[0] = ROW_BYTES as u64;
    let name = current[NAME..].as_ptr().addr() as u64;
    // Keep the record layout independent of the decoder's field indices.
    current[..ROW_WORDS].copy_from_slice(&[
        0, u64::from(std::process::id()), 0, 0,
        lengths(6, 8), name, 0x0042_00e9_0041, // AéB
    ]);
}

fn fixture() -> Vec<u64> {
    let mut buffer = vec![0; 2 * ROW_WORDS];
    write_fixture(&mut buffer);
    buffer
}

#[test]
fn growing_list_and_counted_unicode() {
    let mut calls = 0;
    let snapshot = probe(&AtomicBool::new(false), |buffer| {
        calls += 1;
        if calls < 3 {
            return (STATUS_INFO_LENGTH_MISMATCH, 1);
        }
        write_fixture(buffer);
        (STATUS_SUCCESS, FIXTURE_BYTES)
    }).unwrap();
    assert_eq!(calls, 3);
    assert_eq!(snapshot.activity_for_names(&["aéb"]), Activity::Running);
    assert!(probe(&AtomicBool::new(false), |_| (STATUS_BUFFER_TOO_SMALL, MAX_BUFFER_BYTES + 1)).is_err());
}

#[test]
fn malformed_records_never_report_idle() {
    for stride in [1, FIXTURE_BYTES, ROW_BYTES - 1] {
        let mut sample = fixture();
        sample[0] = stride as u64;
        assert!(decode(&sample, FIXTURE_BYTES).is_err());
    }
    for (field, value) in [
        (NAME_LENGTHS, 0),
        (NAME_LENGTHS, lengths(7, 8)),
        (NAME_LENGTHS, lengths(6, 4)),
        (NAME_POINTER, 0),
        (NAME_POINTER, u64::MAX),
        (NAME, 0),
        (NAME, 0x0042_d800_0041), // Unpaired surrogate
        (NAME, 0x0042_005c_0041), // A\B
        (PID, 0),
    ] {
        let mut sample = fixture();
        sample[ROW_WORDS + field] = value;
        assert!(decode(&sample, FIXTURE_BYTES).is_err());
    }
    let truncated_name = FIXTURE_BYTES - size_of::<u16>() - 1;
    for used in [0, HEADER_BYTES - 1, ROW_BYTES, truncated_name, FIXTURE_BYTES + 1] {
        assert!(decode(&fixture(), used).is_err());
    }
}

#[test]
fn unsupported_class_falls_back_and_second_failure_propagates() {
    let mut out = Snapshot::from_names(["stale"]);
    let cache = AtomicBool::new(false);
    let attempts = std::cell::Cell::new(0);
    let unsupported = || probe(&cache, |_| {
        attempts.set(attempts.get() + 1);
        (STATUS_INVALID_INFO_CLASS, 0)
    });
    with_fallback(&mut out, unsupported, |s| {
        s.add("fallback");
        Ok(())
    }).unwrap();
    assert_eq!(out.activity_for_names(&["fallback"]), Activity::Running);
    assert!(with_fallback(&mut out, unsupported, |_| Err(io::ErrorKind::PermissionDenied.into())).is_err());
    assert_eq!(attempts.get(), 1);
    with_fallback(&mut out, || decode(&fixture(), FIXTURE_BYTES), |_| panic!("unexpected fallback")).unwrap();
    assert_eq!(out.activity_for_names(&["fallback"]), Activity::Idle);
}

#[test]
fn discard_partial_results_before_fallback() {
    let mut sample = fixture();
    sample[ROW_WORDS] = ROW_BYTES as u64;
    let mut result = Snapshot::from_names([] as [&str; 0]);
    with_fallback(&mut result, || decode(&sample, FIXTURE_BYTES), |out| {
        out.add("other.exe");
        Ok(())
    }).unwrap();
    assert_eq!(result.activity_for_names(&["aéb"]), Activity::Idle);
    sample[ROW_WORDS] = 0;
    sample[ROW_WORDS + PID] += 1;
    assert!(decode(&sample, FIXTURE_BYTES).is_err());
}

#[test]
#[ignore = "requires a Windows build with SystemBasicProcessInformation"]
fn compare_collectors() {
    let image = std::env::current_exe().unwrap();
    let name = image.file_name().unwrap().to_str().unwrap();
    let entry = query().unwrap();
    let mut samples = [Vec::new(), Vec::new()];
    for trial in 0..=50 {
        for order in 0..2 {
            let which = (trial + order) % 2;
            let start = std::time::Instant::now();
            let snapshot = if which == 1 {
                capture(entry).unwrap()
            } else {
                let mut out = Snapshot::from_names([] as [&str; 0]);
                tool_help(&mut out).unwrap();
                out
            };
            let elapsed = start.elapsed();
            assert_eq!(snapshot.activity_for_names(&[name]), Activity::Running);
            if trial != 0 {
                samples[which].push(elapsed);
            }
        }
    }
    for (backend, mut samples) in ["Tool Help", "Basic"].into_iter().zip(samples) {
        samples.sort();
        let median = samples[samples.len() / 2];
        let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
        println!("{backend} median={median:?} p95={p95:?}");
    }
}
