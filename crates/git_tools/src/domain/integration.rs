#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Integration {
    Merge,
    Rebase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The full name of a branch, such as `refs/heads/main`.
    Start(String),
    Continue,
    Abort,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    AlreadyUpToDate,
    /// Paths of the files with conflicts, relative to the repository.
    Conflicts(Vec<String>),
}

impl Integration {
    pub fn title(self) -> &'static str {
        match self {
            Self::Merge => "Merge",
            Self::Rebase => "Rebase",
        }
    }

    pub fn command(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
        }
    }

    pub fn arguments(self, step: &Step) -> Vec<String> {
        let mut arguments = vec![self.command().to_string()];
        match step {
            Step::Start(reference) => {
                if self == Self::Merge {
                    arguments.extend(["-m".to_string(), merge_message(reference)]);
                }
                arguments.push(reference.clone());
            }
            Step::Continue => arguments.push("--continue".into()),
            Step::Abort => arguments.push("--abort".into()),
        }
        arguments
    }
}

/// Git writes this by itself only for short names, which a tag with the same name would shadow.
fn merge_message(reference: &str) -> String {
    if let Some(branch) = reference.strip_prefix("refs/remotes/") {
        format!("Merge remote-tracking branch '{branch}'")
    } else {
        let branch = reference.strip_prefix("refs/heads/").unwrap_or(reference);
        format!("Merge branch '{branch}'")
    }
}

pub fn split_paths(output: &str) -> Vec<String> {
    let paths = output.split('\0').filter(|path| !path.is_empty());
    paths.map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_arguments() {
        let start = Step::Start("refs/remotes/origin/main".into());
        assert_eq!(
            Integration::Merge.arguments(&start),
            [
                "merge",
                "-m",
                "Merge remote-tracking branch 'origin/main'",
                "refs/remotes/origin/main"
            ]
        );
        assert_eq!(
            Integration::Rebase.arguments(&start),
            ["rebase", "refs/remotes/origin/main"]
        );
        assert_eq!(merge_message("refs/heads/a"), "Merge branch 'a'");
        assert_eq!(
            Integration::Rebase.arguments(&Step::Abort),
            ["rebase", "--abort"]
        );
    }

    #[test]
    fn splits_paths() {
        assert_eq!(split_paths("a b.txt\0è.txt\0"), ["a b.txt", "è.txt"]);
        assert!(split_paths("").is_empty());
    }
}
