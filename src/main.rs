mod cli;
pub mod config;
pub mod hooks;
pub mod logger;
pub mod state;
pub mod toml;
pub mod util;

#[cfg(test)]
mod tests;

use clap::{CommandFactory, Parser};
use clap_complete::CompleteEnv;
use cli::structs::Cli;
use log::info;

use cli::{
    commit, config as cli_config, eject, featured, insert, install, recover, show, status,
    structs::Commands,
};
use state::AppState;

use crate::{cli::completions, util::get_tapes_data_path};

fn main() -> Result<(), anyhow::Error> {
    // Tab Completion for tapes dynamically
    // It must be at the top here so regular command parsing doesnt interefare
    CompleteEnv::with_factory(Cli::command).complete();

    let cli = Cli::parse();

    enable_colors(!cli.no_color);

    let tapes_data_path = get_tapes_data_path()?;
    let logging_path = tapes_data_path.join("tapes.log");

    logger::init(cli.logging, Some(&logging_path));

    info!("Tapes startup");
    info!("Tapes version: {}", env!("CARGO_PKG_VERSION"));

    match cli.command {
        Commands::Show { name } => show::run(name)?,
        Commands::Insert {
            name,
            path,
            dry_run,
            yes,
            no_hooks,
            exclude,
        } => insert::run(
            &mut load_app()?,
            insert::InsertOptions {
                name,
                path,
                dry_run,
                no_hooks,
                yes,
                quiet: cli.quiet,
                exclude,
                verbose: cli.verbose,
            },
        )?,
        Commands::Status => status::show(load_app()?, cli.verbose)?,
        Commands::Eject { dry_run, no_hooks } => {
            eject::run(&mut load_app()?, dry_run, no_hooks, cli.quiet)?
        }
        Commands::Install {
            source,
            name,
            branch,
            dir,
            no_hooks,
            yes,
            force,
            full_clone,
            edit,
        } => {
            install::run(install::InstallOptions {
                source,
                name,
                branch,
                dir,
                no_hooks,
                yes,
                force,
                full_clone,
                quiet: cli.quiet,
                edit,
            })?;
        }
        Commands::Featured {
            source,
            name,
            no_hooks,
            yes,
            force,
        } => {
            featured::run(source, name, no_hooks, yes, force)?;
        }
        Commands::Config { action } => {
            cli_config::run(action)?;
        }

        Commands::Commit { name } => {
            commit::run(&mut load_app()?, name, cli.quiet)?;
        }

        Commands::Recover => recover::run(&mut load_app()?)?,
    }

    Ok(())
}

fn load_app() -> Result<AppState, anyhow::Error> {
    AppState::load_current()
}

fn enable_colors(enable: bool) {
    if enable {
        yansi::whenever(yansi::Condition::TTY_AND_COLOR);
    } else {
        yansi::disable();
    }
}
