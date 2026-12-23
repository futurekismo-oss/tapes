use std::{
    collections::HashMap,
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, bail};
use log::info;
use yansi::Paint;

use crate::{
    AppState,
    cli::commit::ensure_no_pending_commit,
    cli::insert::Target,
    hooks::run_eject_hooks,
    util::{
        MARKER_FILE_NAME, atomic_swap, get_staging_config_path, get_tapes_default_path,
        get_user_config_dir, load_manifest, pretty_path, validate_correct_tapes_dir_structure,
    },
};

pub fn run(
    app: &mut AppState,
    dry_run: bool,
    no_hooks: bool,
    quiet: bool,
) -> Result<(), anyhow::Error> {
    info!("running eject command");

    let config_dir = get_user_config_dir()?;
    let tapes_config_dir = get_staging_config_path()?;

    info!(
        "config_dir: {}\ntapes_config_dir: {}",
        pretty_path(&config_dir),
        pretty_path(&tapes_config_dir)
    );

    validate_correct_tapes_dir_structure().context("No tapes is currently inserted")?;
    ensure_no_pending_commit()?;

    let tape_name = app
        .active_tape
        .clone()
        .unwrap_or_else(|| "unknown".to_string());

    info!("Tape Name: {:?}", tape_name);

    if dry_run {
        println!(
            "{} {} -> {}",
            "swapped:".bold().green(),
            pretty_path(&config_dir),
            pretty_path(&tapes_config_dir)
        );
        println!("{} {}", "removed".bold(), pretty_path(&tapes_config_dir));
        println!("{}", "cleared AppState".green());
        println!("{} {tape_name}", "ejected".bold());

        return Ok(());
    }

    eject_tapes(app, &config_dir, &tapes_config_dir, quiet, no_hooks)?;
    app.save_current()?;

    println!("\n{}: {}", "Finished Ejecting".bold().green(), tape_name);

    Ok(())
}

pub fn eject_tapes(
    app: &mut AppState,
    config_dir: &Path,
    tapes_config_dir: &Path,
    quiet: bool,
    no_hooks: bool,
) -> Result<(), anyhow::Error> {
    // manifest, tape name, and tape path should be retrieved before app data is cleared by app.eject()
    let tape_path = app.path.clone();
    let tape_name = app
        .active_tape
        .clone()
        .unwrap_or_else(|| "unknown".to_string());
    let manifest = tape_path.as_deref().and_then(|p| load_manifest(p).ok());
    let targets = app.targets.clone().unwrap_or_default();

    app.eject()?;
    app.save_current()?;
    info!("cleared AppState");

    atomic_swap(config_dir, tapes_config_dir).context("atomic swap failed, your original config is untouched, you can delete .config and rename .config.tapes to .config to get your config back")?;
    info!(
        "swapped {} -> {}",
        pretty_path(config_dir),
        pretty_path(tapes_config_dir)
    );

    if !quiet {
        println!(
            "{} {} -> {}",
            "swapped:".bold().green(),
            pretty_path(config_dir),
            pretty_path(tapes_config_dir)
        );
    }

    // Now it will only remove the dir after ensuring .tapes owns it
    if !tapes_config_dir.join(MARKER_FILE_NAME).exists() {
        bail!(
            "{} was not removed, as tapes does not manage it ({MARKER_FILE_NAME} not found)",
            pretty_path(tapes_config_dir)
        );
    }

    rescue_files(tapes_config_dir, config_dir, &targets)?;
    fs::remove_dir_all(tapes_config_dir)
        .context("failed to remove .config.tapes, you can remove it manually")?;

    info!("removed {}", pretty_path(tapes_config_dir));

    if !quiet {
        println!(
            "{} {}",
            "removed:".bold().green(),
            pretty_path(tapes_config_dir)
        );
    }

    info!("running eject hooks now");
    info!("manifest: {:#?}", manifest);

    run_eject_hooks(
        manifest.as_ref(),
        &tape_name,
        tape_path.as_deref(),
        no_hooks,
        quiet,
    )?;

    Ok(())
}

pub fn rescue_files(
    tapes_config_dir: &Path,
    config_dir: &Path,
    targets: &HashMap<String, Target>,
) -> Result<(), anyhow::Error> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let backup = get_tapes_default_path()?
        .join("rescued")
        .join(stamp.to_string());

    for entry in fs::read_dir(tapes_config_dir)? {
        let entry = entry?;
        let name = entry.file_name();

        if name == MARKER_FILE_NAME {
            continue;
        }

        let path = entry.path();
        let target = name.to_str().and_then(|n| targets.get(n));

        if let Some(t) = target
            && fs::read_link(&path).is_ok_and(|dest| dest == t.target_path)
        {
            continue;
        }

        let dest = config_dir.join(&name);

        if target.is_some_and(|t| t.from_tapes) {
            fs::create_dir_all(&backup)?;
            fs::rename(&path, backup.join(&name))?;
            println!(
                "{} {} to {}",
                "saved".bold().green(),
                name.display().bold(),
                pretty_path(&backup)
            );
        } else {
            if dest.symlink_metadata().is_ok() {
                fs::create_dir_all(&backup)?;
                fs::rename(&dest, backup.join(&name))?;
            }
            fs::rename(&path, &dest)?;
            println!(
                "{} {} to {}",
                "kept".bold().green(),
                name.display().bold(),
                pretty_path(config_dir)
            );
        }
    }

    Ok(())
}
