/// Everything that can be brought over, in the order it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImportKind {
    Settings,
    Keymap,
    Tasks,
    DebugConfigs,
    AgentInstructions,
    Snippets,
    Themes,
    Extensions,
    RecentProjects,
}

impl ImportKind {
    /// Name shown in the interface. Kinds made of several items include their number.
    pub fn label(self, count: usize) -> String {
        let (singular, plural) = match self {
            Self::Settings => return "Settings".into(),
            Self::Keymap => return "Keymap".into(),
            Self::Tasks => return "Tasks".into(),
            Self::DebugConfigs => return "Debug configurations".into(),
            Self::AgentInstructions => return "Agent instructions".into(),
            Self::Snippets => ("snippet file", "snippet files"),
            Self::Themes => ("theme", "themes"),
            Self::Extensions => ("extension", "extensions"),
            Self::RecentProjects => ("recent project", "recent projects"),
        };
        let noun = if count == 1 { singular } else { plural };
        format!("{count} {noun}")
    }
}
