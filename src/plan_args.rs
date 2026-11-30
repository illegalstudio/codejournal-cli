use clap::Subcommand;

mod body_help;

#[derive(Subcommand)]
pub enum PlanAction {
    /// Move a closed plan or outdated document to the trash.
    Trash {
        id: String,
    },
    /// Return a plan or document from the trash to its previous state.
    Restore {
        id: String,
    },
    List {
        #[arg(
            long,
            help = "Select a status explicitly; defaults to current docs or active plans"
        )]
        status: Option<String>,
        #[arg(
            long,
            conflicts_with = "status",
            help = "Include every lifecycle status"
        )]
        all: bool,
        #[arg(short, long, help = "Include bodies and full record metadata")]
        verbose: bool,
        #[arg(long)]
        grep: Option<String>,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        all_projects: bool,
        #[arg(
            long,
            conflicts_with = "all_projects",
            help = "List tenant-global docs"
        )]
        global: bool,
        #[arg(
            long,
            conflicts_with_all = ["global", "all_projects"],
            help = "List only this project's docs, excluding global docs"
        )]
        local: bool,
    },
    Create {
        #[arg(long, conflicts_with = "project", help = "Create a tenant-global doc")]
        global: bool,
        #[arg(long)]
        title: String,
        #[arg(long, conflicts_with = "body_file", allow_hyphen_values = true, help = body_help::INLINE)]
        body: Option<String>,
        #[arg(long, help = body_help::FILE)]
        body_file: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        not_before: Option<String>,
        #[arg(long = "ref", help = crate::refs::HELP)]
        refs: Vec<String>,
        #[arg(long, value_delimiter = ',', help = crate::refs::TOPICS_HELP)]
        topics: Vec<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    Show {
        id: String,
        #[arg(long, conflicts_with_all = ["history", "all_revisions"], value_parser = clap::value_parser!(u32).range(1..=2147483647), help = "Fetch only this numbered revision, without history")]
        revision: Option<u32>,
        #[arg(
            long,
            help = "List a page of revision metadata without historical bodies"
        )]
        history: bool,
        #[arg(long, conflicts_with_all = ["history", "before_revision", "revision", "current_only", "body"], help = "Fetch every revision and its content within the server response budget; use --history for larger histories")]
        all_revisions: bool,
        #[arg(long, requires = "history", conflicts_with = "current_only", value_parser = clap::value_parser!(u32).range(1..=2147483647))]
        before_revision: Option<u32>,
        #[arg(long, conflicts_with_all = ["history", "revision", "all_revisions"], help = "Explicitly select the default: current version only, including JSON")]
        current_only: bool,
        #[arg(long, conflicts_with_all = ["history", "all_revisions"], help = "Print only the current or selected revision body")]
        body: bool,
        #[arg(long, conflicts_with_all = ["history", "all_revisions", "before_revision"], help = "Read only this Markdown heading and its subsections")]
        section: Option<String>,
        #[arg(long, conflicts_with_all = ["history", "all_revisions", "before_revision"], value_parser = clap::value_parser!(u32).range(1..=500), help = "Bound the selected body to this many lines")]
        max_lines: Option<u32>,
        #[arg(
            long,
            help = "Fail instead of showing a cached copy when the server cannot be reached"
        )]
        fresh: bool,
    },
    Update {
        id: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long, conflicts_with = "body_file", allow_hyphen_values = true, help = body_help::INLINE)]
        body: Option<String>,
        #[arg(long, help = body_help::FILE)]
        body_file: Option<String>,
        #[arg(long = "ref", help = crate::refs::UPDATE_HELP)]
        refs: Vec<String>,
        #[arg(long = "add-ref", conflicts_with = "refs", help = crate::refs::ADD_HELP)]
        add_refs: Vec<String>,
        #[arg(long, value_delimiter = ',', conflicts_with = "clear_topics", help = crate::refs::TOPICS_HELP)]
        topics: Vec<String>,
        #[arg(long, help = "Docs only: remove every declared topic")]
        clear_topics: bool,
        #[arg(long)]
        note: Option<String>,
        #[arg(long = "base", alias = "based-on")]
        based_on: Option<u32>,
        #[arg(long)]
        agent: Option<String>,
    },
    Status {
        id: String,
        status: String,
        #[arg(long)]
        note: Option<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    Move {
        id: String,
        #[arg(
            long = "to",
            help = "Destination project slug; use @global to make a doc tenant-global"
        )]
        target: String,
        #[arg(
            long,
            alias = "include-linked-logs",
            help = "Also transfer linked live work logs (plans only)"
        )]
        with_logs: bool,
        #[arg(long)]
        note: Option<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Set one numbered Markdown checklist item, preserving other content.
    Step {
        id: String,
        #[arg(value_parser = clap::value_parser!(u32).range(1..))]
        number: u32,
        #[arg(long, required_unless_present = "undone", conflicts_with = "undone")]
        done: bool,
        #[arg(long)]
        undone: bool,
        #[arg(long)]
        note: Option<String>,
    },
    Schedule {
        id: String,
        date: String,
    },
}
