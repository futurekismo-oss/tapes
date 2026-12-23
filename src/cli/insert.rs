use crate::{
    AppState,
    cli::{commit::ensure_no_pending_commit, eject::eject_tapes},
    hooks::run_insert_hooks,
    toml::TapeManifest,
    util::{
        MARKER_FILE_NAME, atomic_swap, find_targets, get_staging_config_path, get_tapes_data,
        get_tapes_default_path, get_user_config_dir, load_manifest, pretty_path, save_state_data,
        yes_or_no_prompt,
    },
};
use anyhow::bail;
use log::{error, info};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::File,
    path::{Path, PathBuf},
};
use yansi::Paint;

use std::fs;
use std::os::unix::fs as unix_fs;

pub struct InsertOptions {
    pub name: Option<String>,
    pub path: Option<PathBuf>,
    pub dry_run: bool,
    pub no_hooks: bool,
    pub yes: bool,
    pub quiet: bool,
    pub verbose: bool,
    pub exclude: Option<Vec<String>>,
}

pub fn run(app: &mut AppState, opts: InsertOptions) -> Result<(), anyhow::Error> {
    info!("starting insert command");

    ensure_no_pending_commit()?;

    let config_dir = get_user_config_dir()?;
    let new_config_dir = get_staging_config_path()?;

    // Fall back to default_tape from config if no name or path is provided
    let default_tape = crate::config::Config::get().default_tape.clone();
    let effective_name = opts.name.or(default_tape);

    // check tape exists first before doing anything or asking to eject
    let (tape_path, manifest) = resolve_tape(effective_name.as_ref(), opts.path)?;
    let tape_name = manifest.tape.name.clone();

    // another tape in? ask user to eject it
    if app.active_tape.is_some() && !opts.dry_run {
        info!("Another tape is currently inserted: {:?}", app.active_tape);

        let prompt = format!("{}.\nEject?", "Another tape is currently inserted".red());
        if !opts.yes && !yes_or_no_prompt(&prompt) {
            bail!("Another tape is currently inserted, doing nothing, exiting");
        };

        eject_tapes(app, &config_dir, &new_config_dir, opts.quiet, opts.no_hooks)?;
        info!("Eject previously active tape successfully");

        app.save_current()?;
    }

    if config_dir.is_symlink() {
        bail!("{} is a symlink, prone to fail", pretty_path(&config_dir));
    }

    info!(
        "App Path: {}\nApp Active tape: {}\n :: Not Saved yet",
        pretty_path(&tape_path),
        tape_name,
    );

    app.path = Some(tape_path);
    app.active_tape = Some(tape_name);

    let targets: HashMap<String, Target> = resolve_targets(app, &new_config_dir, opts.exclude)?;

    if opts.dry_run {
        println!("Created {}...", pretty_path(&new_config_dir));
        info!("Created {}...", pretty_path(&new_config_dir));

        for (name, target) in &targets {
            println!(
                "{}: symlinking {} -> {}",
                name.green().bold(),
                pretty_path(&target.target_path),
                pretty_path(&target.symlink_dest)
            );

            info!(
                "{name}: symlinking {} -> {}",
                pretty_path(&target.target_path),
                pretty_path(&target.symlink_dest)
            );
        }

        return Ok(());
    }

    app.targets = Some(targets);

    if new_config_dir.exists() {
        error!(
            "{} exists - something has gone wrong",
            pretty_path(&new_config_dir)
        );
        bail!(
            ".config.tapes exists, did something go wrong? bug report here https://github.com/futurekismo-oss/tapes/issues"
        );
    }

    fs::create_dir(&new_config_dir)?;
    info!("Created {}", pretty_path(&new_config_dir));

    let marker_path = new_config_dir.join(MARKER_FILE_NAME);
    File::create(&marker_path)?;
    info!("Created: {}", pretty_path(&marker_path));

    if let Err(err) = symlink_targets(
        app.targets.as_ref().expect("app.targets should exist"),
        opts.quiet,
        opts.verbose,
        app.active_tape.as_ref().unwrap().as_str(),
    ) {
        let _ = fs::remove_dir_all(&new_config_dir);
        return Err(err);
    }

    if let Err(err) = atomic_swap(&config_dir, &new_config_dir) {
        let _ = fs::remove_dir_all(&new_config_dir);
        return Err(err.into());
    }
    info!(
        "atomic swapped: {} -> {}",
        pretty_path(&config_dir),
        pretty_path(&new_config_dir)
    );

    save_state_data(app)?;

    if let Some(ref path) = app.path {
        run_insert_hooks(&manifest, path, opts.no_hooks, opts.quiet)?;
    }

    println!(
        "\n{}: {}",
        "Finished Inserting".green(),
        app.active_tape.as_deref().unwrap_or_default()
    );

    Ok(())
}

pub fn resolve_tape(
    name: Option<&String>,
    path: Option<PathBuf>,
) -> anyhow::Result<(PathBuf, TapeManifest)> {
    if let Some(name) = name {
        let name_lower = name.to_lowercase();
        info!("fetching tapes: {name_lower}");

        let manifest = get_tapes_data(&name_lower)?;
        info!("manifest: {:#?}", manifest);

        return Ok((get_tapes_default_path()?.join(&name_lower), manifest));
    }

    if let Some(p) = path {
        info!("Given tape path: {:?}", p);
        return Ok((p.canonicalize()?, load_manifest(&p)?));
    }

    if Path::new("./tape.toml").exists() {
        println!("Found tape.toml in current dir. \nInserting...");

        info!("Found tape.toml in current dir.");

        let cwd = std::env::current_dir()?;
        return Ok((cwd.clone(), load_manifest(&cwd)?));
    }

    anyhow::bail!("No path provided and no tape.toml found in the current directory")
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Target {
    pub(crate) target_path: PathBuf,
    pub(crate) symlink_dest: PathBuf,
    pub(crate) from_tapes: bool,
}

fn resolve_targets(
    app: &AppState,
    new_config_dir: &Path,
    exclude: Option<Vec<String>>,
) -> Result<HashMap<String, Target>, anyhow::Error> {
    info!(
        "Targets to be excluded: {:?}\n",
        exclude.as_deref().unwrap_or_default()
    );

    let config_dir = get_user_config_dir()?;
    let mut targets = HashMap::with_capacity(64);

    let mut add_targets = |dir: &Path, from_tapes: bool| -> Result<(), anyhow::Error> {
        for target_path in find_targets(dir)? {
            let (name, target) = map_target(target_path, new_config_dir, from_tapes);

            let is_excluded = from_tapes
                && exclude
                    .as_deref()
                    .is_some_and(|list| list.iter().any(|item| item == &name));

            if !is_excluded {
                targets.insert(name, target);
            }
        }
        Ok(())
    };

    if config_dir.exists() {
        add_targets(&config_dir, false)?;
    }

    let tapes_path = app.path.as_deref().expect("path just set");
    add_targets(tapes_path, true)?;

    Ok(targets)
}

fn map_target(target_path: PathBuf, new_config_dir: &Path, from_tapes: bool) -> (String, Target) {
    let file_name = target_path.file_name().unwrap().to_owned();
    let target_name = file_name.to_string_lossy().into_owned();
    let symlink_dest = new_config_dir.join(&file_name);

    let resolved_path = match from_tapes {
        true => target_path,
        false => symlink_dest.clone(),
    };

    let target = Target {
        target_path: resolved_path,
        symlink_dest,
        from_tapes,
    };

    (target_name, target)
}

fn symlink_targets(
    targets_map: &HashMap<String, Target>,
    quiet: bool,
    verbose: bool,
    tape_name: &str,
) -> Result<(), anyhow::Error> {
    let mut from_tapes: Vec<(&Path, &Path)> = Vec::new();
    let mut from_config: Vec<(&Path, &Path)> = Vec::new();

    for target in targets_map.values() {
        if let Err(e) = unix_fs::symlink(&target.target_path, &target.symlink_dest) {
            return Err(anyhow::anyhow!(
                "Failed to create symlink {} -> {}: {}",
                pretty_path(&target.symlink_dest),
                pretty_path(&target.target_path),
                e
            ));
        }

        if target.from_tapes {
            from_tapes.push((&target.target_path, &target.symlink_dest));
        } else {
            from_config.push((&target.target_path, &target.symlink_dest));
        }
    }

    if !quiet {
        println!(
            "\n=== {} {} ===",
            "configs from".bold().italic(),
            tape_name.bold().underline()
        );

        for (target_path, symlink_dest) in &from_tapes {
            println!(
                "{}: {} -> {}",
                "symlink".italic().cyan(),
                pretty_path(target_path),
                pretty_path(symlink_dest)
            );
        }

        if verbose {
            println!(
                "\n=== {} {} ===",
                "configs from".bold().italic(),
                ".config".bold().underline()
            );
            for (target_path, symlink_dest) in &from_config {
                println!(
                    "{}: {} -> {}",
                    "symlink".italic().cyan(),
                    pretty_path(target_path),
                    pretty_path(symlink_dest)
                );
            }
        } else {
            println!(
                "{}",
                "...other configs from original .config (hidden, use --verbose to show)".dim()
            )
        }
    }

    Ok(())
}
