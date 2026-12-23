use super::*;

fn with_arguments(program: &str, args: &[&str]) -> Shell {
    Shell::WithArguments {
        program: program.to_string(),
        args: args.iter().map(ToString::to_string).collect(),
        title_override: None,
    }
}

#[test]
fn supports_only_interactive_zsh() {
    assert!(is_supported(&Shell::System, "/bin/zsh"));
    assert!(!is_supported(&Shell::System, "/bin/bash"));
    assert!(is_supported(&Shell::Program("zsh".into()), "/bin/bash"));
    assert!(!is_supported(&Shell::Program("fish".into()), "/bin/zsh"));
    assert!(is_supported(&with_arguments("/bin/zsh", &["-l"]), ""));
    assert!(!is_supported(&with_arguments("/bin/zsh", &["-f"]), ""));
    assert!(!is_supported(&with_arguments("zsh", &["-c", "ls"]), ""));
}

#[test]
fn keeps_the_zdotdir_of_the_user() {
    let directory = Path::new("/data/zsh");

    let mut env = HashMap::default();
    configure_env(&mut env, directory, None);
    assert_eq!(env.get(ZDOTDIR).map(String::as_str), Some("/data/zsh"));
    assert_eq!(env.get(USER_ZDOTDIR), None);

    let mut env = HashMap::default();
    configure_env(&mut env, directory, Some("/inherited".into()));
    assert_eq!(
        env.get(USER_ZDOTDIR).map(String::as_str),
        Some("/inherited")
    );

    let mut env = HashMap::from_iter([(ZDOTDIR.to_string(), "/project".to_string())]);
    configure_env(&mut env, directory, Some("/inherited".into()));
    assert_eq!(env.get(ZDOTDIR).map(String::as_str), Some("/data/zsh"));
    assert_eq!(env.get(USER_ZDOTDIR).map(String::as_str), Some("/project"));
}

#[test]
fn login_shell_is_quiet() {
    assert_eq!(
        quiet_login_shell("/opt/homebrew/bin/zsh", "someone"),
        with_arguments(
            "/usr/bin/login",
            &[
                "-qflp",
                "someone",
                "/bin/zsh",
                "-fc",
                "exec -a -zsh /opt/homebrew/bin/zsh",
            ],
        )
    );
}

#[test]
fn install_replaces_outdated_scripts() -> Result<()> {
    let directory = std::env::temp_dir().join(format!("zsh-integration-{}", std::process::id()));
    fs::create_dir_all(&directory)?;
    fs::write(directory.join(".zshenv"), "outdated")?;

    install(&directory)?;
    for (name, contents) in SCRIPTS {
        assert_eq!(fs::read_to_string(directory.join(name))?, contents);
    }
    assert_eq!(fs::read_dir(&directory)?.count(), SCRIPTS.len());

    fs::remove_dir_all(&directory)?;
    Ok(())
}

/// Runs the installed scripts in a real zsh, away from the user's home.
#[cfg(target_os = "macos")]
#[test]
fn user_files_are_loaded_as_usual() -> Result<()> {
    let root = std::env::temp_dir().join(format!("zsh-integration-home-{}", std::process::id()));
    let (home, directory) = (root.join("home"), root.join("scripts"));
    fs::create_dir_all(&home)?;
    fs::write(home.join(".zshrc"), "from_zshrc=yes\n")?;
    install(&directory)?;

    let mut env = HashMap::default();
    configure_env(&mut env, &directory, None);
    let output = std::process::Command::new("/bin/zsh")
        .args(["-ic", "print -r -- $from_zshrc $HISTFILE ${ZDOTDIR-unset}"])
        .env_clear()
        .env("HOME", &home)
        .envs(&env)
        .output()?;
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("yes {} unset", home.join(".zsh_history").display())
    );

    fs::remove_dir_all(&root)?;
    Ok(())
}
