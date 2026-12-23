use std::fs;

use crate::{
    cli::commit::{self, ensure_no_pending_commit},
    state::AppState,
    util::{
        MARKER_FILE_NAME, atomic_swap, get_staging_config_path, get_user_config_dir,
        validate_correct_tapes_dir_structure,
    },
};

use log::{info, warn};

pub fn run(app: &mut AppState) -> Result<(), anyhow::Error> {
    let config_dir = get_user_config_dir()?;
    let staging_config_dir = get_staging_config_path()?;

    // ensure_no_pending_commit()?;

    if ensure_no_pending_commit().is_err() {
        println!("An unfinished `tapes commit` was found, running `tapes commit` to fix");

        commit::run(app, None, false)?;
    }

    if validate_correct_tapes_dir_structure().is_ok() {
        let msg = "Recover: Everything seems fine.\nExiting...";

        info!("{msg}");
        println!("{msg}");

        return Ok(());
    }

    // If config.tapes doesn't exist, then def, everything has resolved itself before bugging out
    // Just clear the app state
    if !staging_config_dir.exists() {
        warn!("{staging_config_dir:?} doesn't not exist, clearing app state");

        cleanup(app)?;
        return Ok(());
    }

    if staging_config_dir.join(MARKER_FILE_NAME).exists() {
        warn!(
            "{staging_config_dir:?} has {MARKER_FILE_NAME}, It is the symlink config, Removing..."
        );

        fs::remove_dir_all(&staging_config_dir)?;

        cleanup(app)?;
        return Ok(());
    }

    // If config has tapes-managed and config.tapes exists, config.tapes is the og config and a swap is required to resolve
    if config_dir.join(MARKER_FILE_NAME).exists() && staging_config_dir.exists() {
        warn!(
            "{config_dir:?} has {MARKER_FILE_NAME}, {staging_config_dir:?} is the og config, so it failed after a swap, reverting the swap"
        );
        atomic_swap(&config_dir, &staging_config_dir)?;

        // Then delete staging_config_dir
        warn!("{staging_config_dir:?} is now the staging config dir, remove it");
        fs::remove_dir_all(&staging_config_dir)?;

        cleanup(app)?;
        return Ok(());
    }

    Ok(())
}

fn cleanup(app: &mut AppState) -> Result<(), anyhow::Error> {
    app.eject()?;
    app.save_current()?;

    info!("Cleared App State");

    Ok(())
}
