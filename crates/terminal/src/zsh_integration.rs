//! Prompt shown while the user's zsh starts, and a completion menu on Tab.
//!
//! zsh is pointed at our own `.zshenv` through `ZDOTDIR`; that file restores the
//! user's value first, so none of their files are touched or skipped.

use anyhow::{Context as _, Result};
use collections::HashMap;
use std::{fs, path::Path};
use task::Shell;

const ZDOTDIR: &str = "ZDOTDIR";
const USER_ZDOTDIR: &str = "ASTERIDEN_USER_ZDOTDIR";

const SCRIPTS: [(&str, &str); 3] = [
    (".zshenv", include_str!("zsh_integration/zshenv.zsh")),
    ("startup.zsh", include_str!("zsh_integration/startup.zsh")),
    (
        "completion.zsh",
        include_str!("zsh_integration/completion.zsh"),
    ),
];

/// Whether an interactive zsh is about to be started, given the program that
/// [`Shell::System`] stands for.
pub fn is_supported(shell: &Shell, system_shell: &str) -> bool {
    match shell {
        Shell::System => is_zsh(system_shell),
        Shell::Program(program) => is_zsh(program),
        // Arguments may turn off the startup files or run a command.
        Shell::WithArguments { program, args, .. } => {
            is_zsh(program)
                && args
                    .iter()
                    .all(|arg| matches!(arg.as_str(), "-l" | "-i" | "-il" | "-li" | "--login"))
        }
    }
}

/// Writes the scripts to `directory`, leaving up-to-date ones alone.
pub fn install(directory: &Path) -> Result<()> {
    fs::create_dir_all(directory).with_context(|| format!("creating {directory:?}"))?;
    for (name, contents) in SCRIPTS {
        let path = directory.join(name);
        if fs::read_to_string(&path).is_ok_and(|current| current == contents) {
            continue;
        }
        // Another terminal may be reading the script: replace it in one step.
        let temporary = directory.join(format!("{name}.{}.tmp", std::process::id()));
        fs::write(&temporary, contents).with_context(|| format!("writing {temporary:?}"))?;
        fs::rename(&temporary, &path).with_context(|| format!("replacing {path:?}"))?;
    }
    Ok(())
}

/// Points zsh at the scripts in `directory`. `inherited_zdotdir` is the value the
/// shell would have received from the app when `env` does not set one.
pub fn configure_env(
    env: &mut HashMap<String, String>,
    directory: &Path,
    inherited_zdotdir: Option<String>,
) {
    let user_zdotdir = env.remove(ZDOTDIR).or(inherited_zdotdir);
    if let Some(user_zdotdir) = user_zdotdir {
        env.insert(USER_ZDOTDIR.to_string(), user_zdotdir);
    }
    env.insert(
        ZDOTDIR.to_string(),
        directory.to_string_lossy().into_owned(),
    );
}

/// The command that alacritty runs for [`Shell::System`] on macOS, plus `-q`,
/// which hides the "Last login" and "You have mail" lines.
pub fn quiet_login_shell(system_shell: &str, user: &str) -> Shell {
    let name = system_shell.rsplit('/').next().unwrap_or(system_shell);
    Shell::WithArguments {
        program: "/usr/bin/login".to_string(),
        args: vec![
            "-qflp".to_string(),
            user.to_string(),
            "/bin/zsh".to_string(),
            "-fc".to_string(),
            format!("exec -a -{name} {system_shell}"),
        ],
        title_override: None,
    }
}

fn is_zsh(program: &str) -> bool {
    Path::new(program)
        .file_name()
        .is_some_and(|name| name == "zsh")
}

#[cfg(test)]
mod tests;
