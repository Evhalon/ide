use crate::app_project::{AppProject, CommandRole, Framework, LaunchCommand};

/// Prints the covered share of every file, then the total, from an lcov report.
const SUMMARY: &str = r#"awk -F: '/^SF/{f=$2} /^LF/{l=$2} /^LH/{h=$2} /^end_of_record/{t+=l; c+=h; if (l) printf "%5.1f%%  %s\n", 100*h/l, f} END{if (t) printf "%5.1f%%  Total\n", 100*c/t}' coverage/lcov.info"#;

/// Runs the tests of an app and reports how much of its code they cover.
pub fn command(app: &AppProject) -> LaunchCommand {
    let (program, args) = match app.framework {
        Framework::Flutter if cfg!(windows) => (
            app.flutter_program.clone(),
            vec!["test".to_string(), "--coverage".to_string()],
        ),
        Framework::Flutter => (
            "sh".to_string(),
            vec![
                "-c".to_string(),
                format!("\"$0\" test --coverage && {SUMMARY}"),
                app.flutter_program.clone(),
            ],
        ),
        _ => (
            app.package_manager.program().to_string(),
            ["run", "test", "--", "--coverage"].map(str::to_string).to_vec(),
        ),
    };
    LaunchCommand {
        label: format!("Coverage: {}", app.name),
        program,
        args,
        role: CommandRole::App,
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::disallowed_methods, reason = "a test may block")]
    fn summarizes_an_lcov_report() {
        let directory = tempfile::tempdir().expect("temporary folder");
        std::fs::create_dir(directory.path().join("coverage")).expect("coverage folder");
        std::fs::write(
            directory.path().join("coverage/lcov.info"),
            "SF:lib/a.dart\nDA:1,1\nLF:4\nLH:3\nend_of_record\nSF:lib/b.dart\nLF:4\nLH:0\nend_of_record\n",
        )
        .expect("report");
        let output = std::process::Command::new("sh")
            .args(["-c", SUMMARY])
            .current_dir(directory.path())
            .output()
            .expect("awk");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            " 75.0%  lib/a.dart\n  0.0%  lib/b.dart\n 37.5%  Total\n"
        );
    }
}
