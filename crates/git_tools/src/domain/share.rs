#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareService {
    Gist,
    Snippet,
}

impl ShareService {
    pub fn program(self) -> &'static str {
        match self {
            Self::Gist => "gh",
            Self::Snippet => "glab",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Gist => "secret GitHub gist",
            Self::Snippet => "private GitLab snippet",
        }
    }

    /// The text goes through standard input. The file name is joined to its option, so that a
    /// leading dash isn't read as another option.
    pub fn arguments(self, file_name: &str) -> Vec<String> {
        let filename = format!("--filename={file_name}");
        match self {
            Self::Gist => vec!["gist".into(), "create".into(), filename, "-".into()],
            Self::Snippet => vec![
                "snippet".into(),
                "create".into(),
                "--personal".into(),
                "--visibility=private".into(),
                format!("--title={file_name}"),
                filename,
            ],
        }
    }

    pub fn confirmation(self, file_name: &str, line_count: usize) -> String {
        let lines = if line_count == 1 { "line" } else { "lines" };
        let audience = match self {
            Self::Gist => "GitHub, with your account. Anyone with the link can read it",
            Self::Snippet => "GitLab, with your account. Only you can read it",
        };
        format!(
            "{line_count} {lines} of {file_name} will leave this computer and be uploaded to \
             {audience}. Check that there are no passwords or keys."
        )
    }

    pub fn missing_message(self) -> String {
        let (name, site) = match self {
            Self::Gist => ("GitHub", "https://cli.github.com"),
            Self::Snippet => ("GitLab", "https://gitlab.com/gitlab-org/cli"),
        };
        let program = self.program();
        format!("The {name} command line tool ({program}) isn't installed. Get it from {site}")
    }

    pub fn failure_message(self, output: &str) -> String {
        let program = self.program();
        let lowercase = output.to_lowercase();
        let signed_out = ["auth login", "401", "authentication", "unauthorized"];
        if signed_out.iter().any(|text| lowercase.contains(text)) {
            return format!("You aren't signed in. Run \"{program} auth login\" in the terminal.");
        }
        format!("Can't create the {}: {}", self.name(), output.trim())
    }
}

pub fn parse_link(output: &str) -> Option<&str> {
    let mut words = output.split_whitespace().rev();
    words.find(|word| word.starts_with("https://") || word.starts_with("http://"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_asks_for_a_public_gist() {
        assert_eq!(
            ShareService::Gist.arguments("-p.rs"),
            ["gist", "create", "--filename=-p.rs", "-"]
        );
        let snippet = ShareService::Snippet.arguments("a.rs");
        assert!(snippet.contains(&"--visibility=private".to_string()));
    }

    #[test]
    fn reads_links_and_failures() {
        let link = "https://gist.github.com/ada/0123";
        assert_eq!(parse_link(&format!("{link}\n")), Some(link));
        assert_eq!(parse_link("nothing"), None);
        let message = ShareService::Gist
            .failure_message("To get started with GitHub CLI, please run:  gh auth login");
        assert!(message.contains("aren't signed in"));
        let text = ShareService::Gist.confirmation("a.rs", 1);
        assert!(text.starts_with("1 line of a.rs will leave this computer"));
    }
}
