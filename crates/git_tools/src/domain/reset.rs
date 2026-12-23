use super::commit::Commit;

const LISTED: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetMode {
    Soft,
    Mixed,
    Keep,
    Hard,
}

impl ResetMode {
    pub const ALL: [Self; 4] = [Self::Soft, Self::Mixed, Self::Keep, Self::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Self::Soft => "Soft",
            Self::Mixed => "Mixed",
            Self::Keep => "Keep",
            Self::Hard => "Hard",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Soft => "Files don't change. The differences become staged.",
            Self::Mixed => "Files don't change. The differences become unstaged.",
            Self::Keep => {
                "Files move to the chosen commit and local changes are kept. Stops if they overlap."
            }
            Self::Hard => "Files move to the chosen commit and local changes are deleted.",
        }
    }
}

/// What moving HEAD to `sha` leaves behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResetPlan {
    pub sha: String,
    pub changed_files: Vec<String>,
    pub commits: Vec<Commit>,
}

impl ResetPlan {
    pub fn hard_reset_warning(&self) -> String {
        let mut text = String::new();
        if self.changed_files.is_empty() {
            text.push_str("There are no uncommitted changes to lose.\n");
        } else {
            text.push_str("Changes to these files are deleted and can't be recovered:\n");
            push_list(&mut text, self.changed_files.iter().cloned());
        }
        if !self.commits.is_empty() {
            text.push_str("\nThese commits are removed from the current branch:\n");
            let commits = self.commits.iter();
            push_list(
                &mut text,
                commits.map(|commit| format!("{} {}", commit.short_sha(), commit.subject)),
            );
        }
        text.trim_end().to_string()
    }
}

fn push_list(text: &mut String, items: impl ExactSizeIterator<Item = String>) {
    let hidden = items.len().saturating_sub(LISTED);
    for item in items.take(LISTED) {
        text.push_str(&format!("- {item}\n"));
    }
    if hidden > 0 {
        text.push_str(&format!("and {hidden} more\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_what_is_lost() {
        let mut plan = ResetPlan {
            sha: "abc".into(),
            changed_files: (0..10).map(|index| format!("{index}.txt")).collect(),
            commits: vec![Commit {
                sha: "0123456789".into(),
                author: "Ada".into(),
                timestamp: 0,
                subject: "Add login".into(),
                path: None,
            }],
        };
        let text = plan.hard_reset_warning();
        assert!(text.contains("- 7.txt\nand 2 more"), "{text}");
        assert!(text.ends_with("- 0123456 Add login"), "{text}");
        plan.changed_files.clear();
        plan.commits.clear();
        assert_eq!(
            plan.hard_reset_warning(),
            "There are no uncommitted changes to lose."
        );
    }
}
