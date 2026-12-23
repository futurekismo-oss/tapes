use std::path::Path;

use yansi::Paint;

use crate::{
    toml::TapeManifest,
    util::{
        find_targets, get_all_tapes_in_dir, get_tapes_data, get_tapes_default_path, pretty_path,
    },
};

pub fn run(name: Option<String>) -> Result<(), anyhow::Error> {
    let tapes_path = get_tapes_default_path()?;

    if let Some(name) = name {
        let name = name.to_lowercase();
        let tapes = get_tapes_data(&name)?;
        let tapes_dir = tapes_path.join(name);
        display_tape_info(tapes, &tapes_dir);
        return Ok(());
    }

    let tapes_dir = "~/.tapes".underline().red();
    println!("{}", format!("All Tapes (in {tapes_dir})").bold().wrap());

    let tapes = get_all_tapes_in_dir(&tapes_path)?;
    if tapes.is_empty() {
        println!("{}", "No tapes installed yet".red().italic());
        return Ok(());
    }

    for tape in tapes {
        if let Some(name) = tape.file_name().and_then(|n| n.to_str()) {
            println!(" • {name}");
        }
    }

    Ok(())
}

pub fn display_tape_info(tape: TapeManifest, tapes_path: &Path) {
    println!("{} {}", "Name:".bold(), tape.tape.name.green().bold());

    // Tapes description should not be required
    if let Some(description) = &tape.tape.desc {
        println!("{} {}", "Description:".bold(), description.italic());
    }

    println!("{} {}", "Path:".bold(), pretty_path(tapes_path));

    if let Some(dependencies) = &tape.tape.dependencies {
        println!("\n{}", "Dependencies".bold().underline());

        for deps in dependencies {
            println!(" • {}", deps.cyan());
        }
    }

    if let Some(hooks) = &tape.hooks {
        println!("\n{}", "Hooks".bold().underline());
        print_hooks_section("Install", &hooks.install);
        print_hooks_section("Insert", &hooks.insert);
        print_hooks_section("Eject", &hooks.eject);
    }

    if let Ok(targets) = find_targets(tapes_path) {
        println!("\n{}", "Targets".bold().underline());

        for target in targets {
            let folder_name = target
                .file_name()
                .expect("targets should exist")
                .to_string_lossy();
            println!(" • {}", folder_name.blue());
        }
    }
}

fn print_hooks_section(label: &str, hooks: &[String]) {
    if !hooks.is_empty() {
        println!("  {}:", label.yellow());
        for hook in hooks {
            println!("   • {}", hook.dim());
        }
    }
}
