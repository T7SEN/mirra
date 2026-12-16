// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-VAR-05, the file part: the saved Variety run.

use super::*;

fn run_path() -> &'static Path {
    Path::new(VARIETY_PATH)
}

fn bad_run_path() -> &'static Path {
    Path::new(VARIETY_BAD_PATH)
}

/// Built by hand so these tests do not depend on `plan`. `live` is false because it is never
/// saved, so the run that loads back is this one.
fn paused_run() -> Run {
    Run {
        config: RunConfig {
            count: 3,
            ..RunConfig::default()
        },
        queue: vec![101, 102, 103],
        finished: vec![101],
        phase: Phase::Paused(Box::new(Phase::Playing {
            index: 1,
            played_ms: 42_000,
        })),
        restarts: 1,
        live: false,
    }
}

/// REQ-VAR-05: a saved run loads back as saved, without the live flag; a cleared run is stored
/// as `null` and loads as no run, and so does a missing file.
#[test]
fn cleared_run_loads_as_none() -> TestResult {
    let fs = MemFs::new(base_time());
    assert_eq!(load_run(&fs)?, None);

    let mut live = paused_run();
    live.live = true;
    save_run(&fs, &live)?;
    assert_eq!(load_run(&fs)?, Some(paused_run()));

    let gap = Run {
        phase: Phase::Gap {
            index: 1,
            left_ms: 5_000,
        },
        ..paused_run()
    };
    save_run(&fs, &gap)?;
    assert_eq!(load_run(&fs)?, Some(gap));

    clear_run(&fs)?;
    assert_eq!(fs.contents(run_path()), Some(b"null".to_vec()));
    assert_eq!(load_run(&fs)?, None);
    assert!(!fs.exists(bad_run_path()));
    // Two saves and one clear, each a single write to the run file, and the loads wrote nothing.
    assert_eq!(fs.write_count(), 3);
    assert_eq!(fs.paths(), vec![PathBuf::from(VARIETY_PATH)]);

    let (_dir, disk) = disk_fs()?;
    assert_eq!(load_run(&disk)?, None);
    save_run(&disk, &paused_run())?;
    assert_eq!(load_run(&disk)?, Some(paused_run()));
    clear_run(&disk)?;
    assert_eq!(disk.read(run_path())?, b"null");
    assert_eq!(load_run(&disk)?, None);
    assert_eq!(disk.read(bad_run_path()), Err(FsError::NotFound));

    fs.set_fail_writes(true);
    assert!(matches!(
        save_run(&fs, &paused_run()),
        Err(StoreError::Write(FsError::Io(_)))
    ));
    assert!(matches!(
        clear_run(&fs),
        Err(StoreError::Write(FsError::Io(_)))
    ));
    assert_eq!(fs.contents(run_path()), Some(b"null".to_vec()));
    Ok(())
}

/// REQ-VAR-05: a run file that does not parse is renamed to variety.bad.json, replacing an older
/// one, and no run loads; a rename that fails is reported and leaves the file where it was.
#[test]
fn corrupt_run_file_is_kept_aside() -> TestResult {
    let fs = MemFs::new(base_time());
    fs.insert(bad_run_path(), b"an older damaged run", base_time());
    for damaged in [&b"{not json"[..], br#"{"queue":"x"}"#, b""] {
        fs.insert(run_path(), damaged, base_time());
        assert_eq!(load_run(&fs)?, None);
        assert_eq!(fs.contents(bad_run_path()), Some(damaged.to_vec()));
        assert!(!fs.exists(run_path()));
        assert_eq!(load_run(&fs)?, None);
    }
    assert_eq!(fs.write_count(), 0);

    let (_dir, disk) = disk_fs()?;
    disk.write_atomic(bad_run_path(), b"an older damaged run")?;
    disk.write_atomic(run_path(), b"[")?;
    assert_eq!(load_run(&disk)?, None);
    assert_eq!(disk.read(bad_run_path())?, b"[");
    assert_eq!(disk.read(run_path()), Err(FsError::NotFound));

    let error = FsError::Io("the file is in use".to_owned());
    let stuck = ScriptedFs::new(Ok(b"[".to_vec()), Err(error.clone()));
    assert_eq!(load_run(&stuck), Err(StoreError::SetAside(error)));
    assert_eq!(stuck.renames.get(), 1);
    assert_eq!(stuck.writes.get(), 0);
    Ok(())
}

/// The bytes `save_run` writes for `run`, which does not check the config.
fn saved_bytes(run: &Run) -> Result<Vec<u8>, Box<dyn Error>> {
    let fs = MemFs::new(base_time());
    save_run(&fs, run)?;
    Ok(fs.contents(run_path()).ok_or("save_run wrote no file")?)
}

fn with_config(count: u32, minutes: u32, gap_secs: u32) -> Run {
    Run {
        config: RunConfig {
            count,
            minutes,
            gap_secs,
            skip_played: true,
        },
        ..paused_run()
    }
}

/// REQ-VAR-05: a run file whose config is out of range, such as 0 minutes or more minutes than a
/// stand-in limit can hold, is renamed to variety.bad.json like a corrupt one and no run loads;
/// the edges of every range still load.
#[test]
fn run_with_bad_config_is_kept_aside() -> TestResult {
    let bad = [
        with_config(3, 0, 5),
        with_config(3, u32::MAX, 5),
        with_config(3, 601, 5),
        with_config(0, 1, 5),
        with_config(501, 1, 5),
        with_config(3, 1, 3_601),
    ];
    for run in &bad {
        let bytes = saved_bytes(run)?;
        let fs = MemFs::new(base_time());
        fs.insert(run_path(), &bytes, base_time());
        assert_eq!(load_run(&fs)?, None, "{:?}", run.config);
        assert_eq!(fs.contents(bad_run_path()), Some(bytes));
        assert!(!fs.exists(run_path()));
        assert_eq!(fs.write_count(), 0);
    }

    for run in [with_config(1, 1, 0), with_config(500, 600, 3_600)] {
        let fs = MemFs::new(base_time());
        fs.insert(run_path(), &saved_bytes(&run)?, base_time());
        assert_eq!(load_run(&fs)?, Some(run));
        assert!(!fs.exists(bad_run_path()));
    }

    let (_dir, disk) = disk_fs()?;
    let bytes = saved_bytes(&with_config(3, 0, 5))?;
    disk.write_atomic(run_path(), &bytes)?;
    assert_eq!(load_run(&disk)?, None);
    assert_eq!(disk.read(bad_run_path())?, bytes);
    assert_eq!(disk.read(run_path()), Err(FsError::NotFound));

    let error = FsError::Io("the file is in use".to_owned());
    let stuck = ScriptedFs::new(Ok(bytes), Err(error.clone()));
    assert_eq!(load_run(&stuck), Err(StoreError::SetAside(error)));
    assert_eq!(stuck.renames.get(), 1);
    assert_eq!(stuck.writes.get(), 0);
    Ok(())
}
