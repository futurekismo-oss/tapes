use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use log::{info, warn};
use yansi::Paint;

use crate::{
    cli::{
        commit::{self, ensure_no_pending_commit},
        eject::rescue_files,
    },
    state::AppState,
    util::{
        MARKER_FILE_NAME, atomic_swap, get_staging_config_path, get_tapes_default_path,
        get_user_config_dir, validate_correct_tapes_dir_structure,
    },
};

pub fn run(app: &mut AppState) -> Result<(), anyhow::Error> {
    let config_dir = get_user_config_dir()?;
    let staging_config_dir = get_staging_config_path()?;

    if ensure_no_pending_commit().is_err() {
        println!(
            "{} running '{}' to fix it",
            "An unfinished commit was found,".yellow(),
            "tapes commit".cyan().bold()
        );
        return commit::run(app, None, false);
    }

    if validate_correct_tapes_dir_structure().is_ok() {
        let msg = "Recover: Everything seems fine.\nExiting...";
        info!("{msg}");
        println!("{}", msg.green());
        return Ok(());
    }

    if !staging_config_dir.exists() {
        warn!("{staging_config_dir:?} does not exist, clearing app state");
        println!("{}", "Clearing stale app state".yellow());
        return cleanup(app);
    }

    if staging_config_dir.join(MARKER_FILE_NAME).exists() {
        warn!("{staging_config_dir:?} is the symlink config, removing");
        println!("{}", "Removing leftover symlink directory".yellow());
        remove_safely(app, &staging_config_dir, &config_dir)?;
        return cleanup(app);
    }

    if config_dir.join(MARKER_FILE_NAME).exists() {
        warn!("{staging_config_dir:?} is the original config, reverting the swap");
        println!("{}", "Restoring your original config".yellow());
        atomic_swap(&config_dir, &staging_config_dir)?;
        remove_safely(app, &staging_config_dir, &config_dir)?;
        return cleanup(app);
    }

    println!(
        "{}",
        "Could not recover automatically, check ~/.config by hand"
            .red()
            .bold()
    );
    Ok(())
}

fn remove_safely(app: &AppState, farm: &Path, config_dir: &Path) -> Result<(), anyhow::Error> {
    if let Some(targets) = &app.targets {
        rescue_files(farm, config_dir, targets)?;
        fs::remove_dir_all(farm)?;
        return Ok(());
    }

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let rescued = get_tapes_default_path()?.join("rescued");
    fs::create_dir_all(&rescued)?;
    fs::rename(farm, rescued.join(stamp.to_string()))?;
    println!("Moved the leftover directory to {rescued:?}");
    Ok(())
}

fn cleanup(app: &mut AppState) -> Result<(), anyhow::Error> {
    app.eject()?;
    app.save_current()?;

    info!("Cleared App State");
    println!("{}", "Recovered".green().bold());

    Ok(())
}
