use crate::completions::TapeCompleter;
use clap::{Parser, Subcommand};
use clap_complete::engine::ArgValueCompleter;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "tapes", version, about = "Atomic per-target dotfile switcher")]
pub struct Cli {
    /// Enable logging output
    #[arg(short, long, global = true)]
    pub logging: bool,

    /// Increase the verbosity of some commands
    #[arg(short, long, global = true)]
    pub verbose: bool,

    /// Reduce the verbosity of commands
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Disable colored output
    #[arg(long, global = true)]
    pub no_color: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Insert a tape from the library or an arbitrary path.
    Insert {
        /// Library name (e.g. `dms`). Defaults to manifest name with --path or default_tape in config.
        #[arg(add = ArgValueCompleter::new(TapeCompleter))]
        name: Option<String>,
        /// Arbitrary tape directory (e.g. a cloned ii-end4 fork).

        #[arg(long, short)]
        path: Option<PathBuf>,
        /// Plan only; touch nothing.
        #[arg(long)]
        dry_run: bool,

        /// Automatically approve and run install hooks without prompting.
        #[arg(short = 'y', long = "yes")]
        yes: bool,

        /// Skip pre/post hooks.
        #[arg(long)]
        no_hooks: bool,

        /// Exclude specific targets during insert
        #[arg(short = 'x', long, value_delimiter = ',')]
        exclude: Option<Vec<String>>,
    },

    /// Eject the active tape (or the named one).
    Eject {
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        no_hooks: bool,
    },

    /// Show active stack + records.
    Status,

    /// List library tapes or detail one.
    #[command(visible_alias = "list")]
    Show {
        /// Name of tape
        #[arg(add = ArgValueCompleter::new(TapeCompleter))]
        name: Option<String>,
    },

    /// Install a tape from a local path or Git repository into ~/.tapes.
    Install {
        /// Local directory path or Git repository URL / shorthand (user/repo).
        source: String,

        /// Custom name for the tape (defaults to folder or repository name).
        #[arg(short, long)]
        name: Option<String>,

        /// Specific branch, tag, or commit to clone (for Git repositories).
        #[arg(short, long)]
        branch: Option<String>,

        /// Specific dir from the Git repository
        #[arg(short, long)]
        dir: Option<String>,

        /// Skip install hooks.
        #[arg(long)]
        no_hooks: bool,

        /// Automatically approve and run install hooks without prompting.
        #[arg(short = 'y', long = "yes")]
        yes: bool,

        /// Overwrite existing tape installation.
        #[arg(short, long)]
        force: bool,

        /// Perform full clone instead of shallow clone (--depth 1).
        #[arg(long)]
        full_clone: bool,

        /// Open the tape.toml in the editor
        #[arg(short, long)]
        edit: bool,
    },

    /// Install a ready-made tape from the Official Repo (https://github.com/futurekismo-oss/featured-tapes)
    #[command(name = "install-featured")]
    Featured {
        /// Name of featured tape to install
        source: String,

        /// Custom name for the tape (defaults to folder or repository name).        
        #[arg(short, long)]
        name: Option<String>,

        /// Skip install hooks.
        #[arg(long)]
        no_hooks: bool,

        /// Automatically approve and run install hooks without prompting.
        #[arg(short = 'y', long = "yes")]
        yes: bool,

        /// Overwrite existing tape installation.
        #[arg(short, long)]
        force: bool,
    },

    /// Manage global tapes configuration.
    Config {
        #[command(subcommand)]
        action: Option<crate::cli::config::ConfigAction>,
    },

    /// Convert the current tape into your default config.
    Commit {
        /// Name of tape to make your new config, if not provided defaults to currently inserted tape.
        #[arg(add = ArgValueCompleter::new(TapeCompleter))]
        name: Option<String>,
    },

    /// Recover your config state after a tapes failure
    Recover,
}
