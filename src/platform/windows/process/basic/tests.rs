// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use super::super::{query, tool_help, with_fallback};
use crate::Activity;

fn fixture() -> Vec<u64> {
    let mut buffer = vec![0; 14];
    buffer[0] = 56;
    buffer[8] = u64::from(std::process::id());
    buffer[11] = (8 << 16) | 6;
    buffer[12] = buffer.as_ptr().addr() as u64 + 104;
    buffer[13] = 0x0042_00e9_0041;
    buffer
}

#[test]
fn growing_list_and_counted_unicode() {
    let mut calls = 0;
    let snapshot = probe(&AtomicBool::new(false), |buffer| {
        calls += 1;
        if calls < 3 {
            return (0xc0000004, 1);
        }
        buffer[..14].copy_from_slice(&fixture());
        buffer[12] = buffer.as_ptr().addr() as u64 + 104;
        (0, 112)
    }).unwrap();
    assert_eq!(calls, 3);
    assert_eq!(snapshot.activity_for_names(&["aéb"]), Activity::Running);
    assert!(probe(&AtomicBool::new(false), |_| (0xc0000023, LIMIT + 1)).is_err());
}

#[test]
fn malformed_records_never_report_idle() {
    for (field, value) in [(0, 1), (0, 112), (0, 55), (11, 0), (11, 0x80007),
                           (11, 0x40006), (12, 0), (12, u64::MAX), (13, 0), (13, 0x0042_d800_0041), (13, 0x0042_005c_0041), (8, 0)] {
        let mut bytes = fixture();
        bytes[field] = value;
        assert!(decode(&bytes, 112).is_err());
    }
    for used in [0, 47, 56, 109, 113] {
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
        (0xc0000003, 0)
    });
    with_fallback(&mut out, unsupported, |s| {
        s.add("fallback");
        Ok(())
    }).unwrap();
    assert_eq!(out.activity_for_names(&["fallback"]), Activity::Running);
    assert!(with_fallback(&mut out, unsupported, |_| Err(io::ErrorKind::PermissionDenied.into())).is_err());
    assert_eq!(attempts.get(), 1);
    with_fallback(&mut out, || decode(&fixture(), 112), |_| panic!("unexpected fallback")).unwrap();
    assert_eq!(out.activity_for_names(&["fallback"]), Activity::Idle);
}

#[test]
fn discard_partial_results_before_fallback() {
    let mut sample = fixture();
    sample[7] = 56;
    let mut result = Snapshot::from_names([] as [&str; 0]);
    with_fallback(&mut result, || decode(&sample, 112), |out| {
        out.add("other.exe");
        Ok(())
    }).unwrap();
    assert_eq!(result.activity_for_names(&["aéb"]), Activity::Idle);
    sample[7] = 0;
    sample[8] += 1;
    assert!(decode(&sample, 112).is_err());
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
        println!("{backend} median={:?} p95={:?}", samples[25], samples[47]);
    }
}
