use std::{
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, bail};
use dirs::{config_dir, data_dir, home_dir};
use log::info;
use nix::fcntl::{RenameFlags, renameat2};
use yansi::Paint;

use crate::{state::AppState, toml::TapeManifest};

// Loads and parses the tape.toml manifest from a tape directory.
pub fn load_manifest(tape_dir: &Path) -> Result<TapeManifest, anyhow::Error> {
    let manifest_path = tape_dir.join("tape.toml");
    info!("manifest path: {}", pretty_path(&manifest_path));

    if !manifest_path.exists() {
        bail!("a tape.toml does not exist in {}", pretty_path(tape_dir));
    }

    let content = std::fs::read_to_string(&manifest_path)
        .with_context(|| format!("Failed to read manifest at {}", pretty_path(&manifest_path)))?;

    let manifest: TapeManifest = toml::from_str(&content).with_context(|| {
        format!(
            "Failed to parse manifest at {}",
            pretty_path(&manifest_path)
        )
    })?;

    Ok(manifest)
}

// Loads the manifest of a tape registered under the default tapes path.
pub fn get_tapes_data(tape_name: &str) -> Result<TapeManifest, anyhow::Error> {
    let tapes_path = get_tapes_default_path()?;
    info!("tapes path: {}", pretty_path(&tapes_path));

    if !tapes_path.is_dir() {
        bail!("{} is not a valid directory", pretty_path(&tapes_path));
    }

    let tape_dir = tapes_path.join(tape_name);
    info!("tape dir: {}", pretty_path(&tape_dir));

    load_manifest(&tape_dir)
}

pub const STAGING_DIR_NAME: &str = ".config.tapes";
pub const MARKER_FILE_NAME: &str = ".tapes-managed";

pub fn get_home_dir() -> Result<PathBuf, anyhow::Error> {
    home_dir().context("Could not find home directory")
}

pub fn get_staging_config_path() -> Result<PathBuf, anyhow::Error> {
    let home = get_home_dir()?;
    Ok(home.join(STAGING_DIR_NAME))
}

pub fn get_user_config_dir() -> Result<PathBuf, anyhow::Error> {
    config_dir().context("Could not find config directory")
}

pub fn get_tapes_default_path() -> Result<PathBuf, anyhow::Error> {
    let home = get_home_dir()?;
    let tapes_dir = home.join(".tapes");

    if !tapes_dir.exists() {
        fs::create_dir_all(&tapes_dir)?;
    }
    Ok(tapes_dir)
}

pub fn get_tapes_data_path() -> Result<PathBuf, anyhow::Error> {
    let local_dir = data_dir().context("Could not get local dir")?;
    let tapes_data_path = local_dir.join("tapes");

    if !tapes_data_path.exists() {
        std::fs::create_dir_all(&tapes_data_path)?;
    }

    Ok(tapes_data_path)
}

pub fn save_state_data(data: &mut AppState) -> Result<(), anyhow::Error> {
    data.save_current()
}

pub fn find_targets(path: &Path) -> Result<Vec<PathBuf>, anyhow::Error> {
    let mut detected: Vec<PathBuf> = Vec::new();

    // skip repo metadata and tape manifests so only real app configs get symlinked into ~/.config
    const BUILTIN_IGNORED: &[&str] = &[
        "tape.toml",
        ".git",
        ".gitattributes",
        "README.md",
        ".github",
        ".gitignore",
        ".editorconfig",
        "setup.sh",
        "LICENSE",
        MARKER_FILE_NAME,
    ];

    if !path.exists() {
        return Ok(detected);
    }

    let user_ignored = &crate::config::Config::get().targets.ignore;

    for target in fs::read_dir(path)? {
        let target = target?;

        if let Some(name) = target.file_name().to_str() {
            if BUILTIN_IGNORED.contains(&name) || user_ignored.iter().any(|i| i == name) {
                continue;
            }
            detected.push(target.path());
        }
    }

    Ok(detected)
}

pub fn atomic_swap<P: AsRef<Path>, Q: AsRef<Path>>(path1: P, path2: Q) -> io::Result<()> {
    renameat2(
        nix::fcntl::AT_FDCWD, // Uses AT_FDCWD (relative to current working directory)
        path1.as_ref(),
        nix::fcntl::AT_FDCWD, // Uses AT_FDCWD
        path2.as_ref(),
        RenameFlags::RENAME_EXCHANGE,
    )
    .map_err(|e| io::Error::from_raw_os_error(e as i32))
}

pub fn validate_correct_tapes_dir_structure() -> Result<(), anyhow::Error> {
    let config_dir = get_user_config_dir()?;
    let tapes_config_dir = get_staging_config_path()?;

    if !config_dir.exists() {
        bail!("{} doesn't exist, exiting", pretty_path(&config_dir));
    }
    info!("{} exists", pretty_path(&config_dir));

    if !tapes_config_dir.exists() {
        bail!("{} doesn't exist, exiting", pretty_path(&tapes_config_dir));
    }
    info!("{} exists", pretty_path(&tapes_config_dir));

    let marker_path = config_dir.join(MARKER_FILE_NAME);
    if !marker_path.exists() {
        bail!("{} is not managed by tapes", pretty_path(&config_dir))
    }
    info!("{} exists", pretty_path(&marker_path));

    Ok(())
}

pub fn yes_or_no_prompt(message: &str) -> bool {
    use std::io::Write;

    print!("{} (y/n): ", message.bold().italic().wrap());
    let _ = std::io::stdout().flush();

    let mut input = String::new();
    if std::io::stdin().read_line(&mut input).is_err() {
        return false;
    }

    input.trim().eq_ignore_ascii_case("y")
}

pub fn expand_tilde(path_str: &str) -> PathBuf {
    if let Some(rest) = path_str.strip_prefix("~/")
        && let Some(home) = home_dir()
    {
        return home.join(rest);
    }
    if path_str == "~"
        && let Some(home) = home_dir()
    {
        return home;
    }
    PathBuf::from(path_str)
}

pub fn get_all_tapes_in_dir(tapes_path: &Path) -> Result<Vec<PathBuf>, anyhow::Error> {
    let mut found_tapes: Vec<PathBuf> = Vec::new();

    if let Ok(entries) = fs::read_dir(tapes_path) {
        for entry in entries {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() && path.join("tape.toml").exists() {
                found_tapes.push(path);
            }
        }
    }

    Ok(found_tapes)
}

pub fn pretty_path(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    let text = if let Some(rel) = home_dir().and_then(|home| path.strip_prefix(home).ok()) {
        format!("~/{}", rel.display())
    } else {
        path.display().to_string()
    };

    text.bold().to_string()
}

pub fn check_for_dependencies(manifest: &TapeManifest, yes: bool) {
    let Some(dependencies) = &manifest.tape.dependencies else {
        return;
    };

    let missing_dependencies: Vec<&String> = dependencies
        .iter()
        .filter(|dep| !which::which(dep).is_ok())
        .collect();

    if missing_dependencies.is_empty() {
        return;
    }

    println!(
       "{}", "\nThese dependencies were not detected. \nPlease make sure you have them before continuing".italic()
    );

    for dep in missing_dependencies {
        println!(" • {}", dep);
    }

    if !yes {
        yes_or_no_prompt("\nContinue:");
    }
}

pub fn get_editor() -> String {
    let common_editors = ["hx", "helix", "code", "micro", "nvim", "vim", "vi"];

    let from_env = ["VISUAL", "EDITOR"]
        .into_iter()
        .find_map(|var| std::env::var(var).ok().filter(|s| !s.trim().is_empty()));

    let from_path = common_editors
        .into_iter()
        .find(|cmd| which::which(cmd).is_ok())
        .map(String::from);

    from_env.or(from_path).unwrap_or_else(|| "nano".into())
}
