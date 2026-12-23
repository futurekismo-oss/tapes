use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{
    cli::{
        eject::eject_tapes,
        insert::{self, InsertOptions},
        show,
    },
    state::AppState,
    util::{
        get_home_dir, get_staging_config_path, get_tapes_default_path, get_user_config_dir,
        pretty_path, validate_correct_tapes_dir_structure, yes_or_no_prompt,
    },
};
use anyhow::{Context, bail};
use dirs::home_dir;
use log::{info, warn};
use yansi::Paint;

pub fn run(app: &mut AppState, name: Option<String>, quiet: bool) -> Result<(), anyhow::Error> {
    info!("Running commit command");

    if pending()?.is_none() {
        if let Some(tape_name) = name
            && app.active_tape.as_deref() != Some(&tape_name.to_lowercase())
        {
            insert_tape(app, tape_name)?;
        }

        if validate_correct_tapes_dir_structure().is_err() {
            show::run(None)?;

            bail!("no tape is inserted, specify one to commit");
        }

        if !copy_commit(app, quiet)? {
            return Ok(());
        }
    }

    finish(app, quiet)
}

fn copy_commit(app: &AppState, quiet: bool) -> Result<bool, anyhow::Error> {
    let config = get_user_config_dir()?;
    let _home = home_dir().context("Could not get home dir")?;
    let targets = get_tapes_target(app)?;

    let tape_name = app.active_tape.as_deref().context("No active tape")?;

    if targets.is_empty() {
        bail!("This tape has nothing to commit");
    }

    println!("\n=== {} ===", "Configs to commit".bold());
    for name in targets.keys() {
        println!(" • {name}");
    }

    let prompt = format!("{}", "\nMake these your permanent config?".italic());
    if !yes_or_no_prompt(&prompt) {
        return Ok(false);
    }

    let work_dir = work_dir()?;
    let copying = work_dir.join("copying");
    if copying.exists() {
        fs::remove_dir_all(&copying)?;
    }
    fs::create_dir_all(&copying)?;

    for name in targets.keys() {
        let source = config.join(name).canonicalize()?;
        let copy = copying.join(name);
        if !quiet {
            println!(
                "{}: {} -> {}",
                "Copying".green().italic(),
                pretty_path(&source),
                pretty_path(&copy)
            );
        }

        let status = Command::new("cp")
            .arg("-a")
            .arg(&source)
            .arg(copy)
            .status()?;
        if !status.success() {
            bail!("failed to copy {source:?}, your config was not changed");
        }
    }

    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    let stamp = format!("before-{tape_name}-{stamp}");
    fs::rename(copying, work_dir.join(format!("ready-{stamp}")))?;

    Ok(true)
}

fn finish(app: &mut AppState, quiet: bool) -> Result<(), anyhow::Error> {
    let Some((ready, stamp)) = pending()? else {
        bail!("Nothing to finish");
    };
    let config = get_user_config_dir()?;
    let home = get_staging_config_path()?;
    let inserted = validate_correct_tapes_dir_structure().is_ok();

    let backup_name = format!("config-{stamp}");
    let safe = get_tapes_default_path()?.join(&backup_name);

    if inserted {
        fs::create_dir_all(&safe)?;
        fs::write(
            safe.join("tape.toml"),
            format!("[tape]\nname = \"{backup_name}\""),
        )?;

        for entry in fs::read_dir(&ready)? {
            let name = entry?.file_name();
            let old = home.join(&name);
            let saved = safe.join(&name);

            // Move current config out, skipped if already done or there is none.
            if saved.symlink_metadata().is_err() && old.symlink_metadata().is_ok() {
                fs::rename(&old, &saved)?;
            }

            // Move the new one from tapes in
            fs::rename(ready.join(&name), &old)?;
        }

        eject_tapes(app, &config, &home, quiet, true)?;
    } else if fs::read_dir(&ready)?.next().is_some() {
        warn!(
            "no tape is inserted but {} still has files, check it by hand",
            pretty_path(&ready)
        );

        bail!(
            "no tape is inserted but {} still has files, check it by hand",
            pretty_path(&ready)
        );
    } else if home.exists() {
        println!("Warning: check {} for leftover files", pretty_path(&home));

        warn!("Warning: check {} for leftover files", pretty_path(&home));
    }

    // Cleanup
    app.eject()?;
    app.save_current()?;
    fs::remove_dir_all(work_dir()?)?;

    println!("Committed. Your old config is the tape `{backup_name}`");

    Ok(())
}

fn insert_tape(app: &mut AppState, tape_name: String) -> Result<(), anyhow::Error> {
    let insert_opts = InsertOptions {
        name: Some(tape_name),
        path: None,
        dry_run: false,
        no_hooks: true,
        yes: false,
        quiet: true,
        exclude: None,
        verbose: false,
    };

    insert::run(app, insert_opts)
}

fn work_dir() -> Result<PathBuf, anyhow::Error> {
    Ok(get_home_dir()?.join(".tapes-commit"))
}

fn pending() -> Result<Option<(PathBuf, String)>, anyhow::Error> {
    let work_dir = work_dir()?;

    if !work_dir.exists() {
        return Ok(None);
    }

    for entry in fs::read_dir(work_dir)? {
        let entry = entry?;
        if let Some(stamp) = entry.file_name().to_string_lossy().strip_prefix("ready-") {
            return Ok(Some((entry.path(), stamp.to_string())));
        }
    }

    Ok(None)
}

pub fn ensure_no_pending_commit() -> Result<(), anyhow::Error> {
    if pending()?.is_some() {
        bail!("a commit was interrupted, run `tapes commit` to finish it");
    }
    Ok(())
}

fn get_tapes_target(app: &AppState) -> Result<HashMap<&str, &Path>, anyhow::Error> {
    let Some(targets) = &app.targets else {
        return Ok(HashMap::new());
    };

    let mut tapes_targets: HashMap<&str, &Path> = HashMap::new();

    for (name, target) in targets {
        if !target.from_tapes {
            continue;
        }
        tapes_targets.insert(name.as_str(), target.target_path.as_path());
    }

    Ok(tapes_targets)
}
