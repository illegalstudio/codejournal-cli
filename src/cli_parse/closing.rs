//! The last line of an argument error. Agents often keep only the final line of a failed
//! command, and clap ends every error with a generic pointer to `--help`, so the rejected
//! argument, the command and the fact that nothing ran are restated there.
use clap::Command;
use clap::error::{ContextKind, ContextValue, Error, ErrorKind};

pub fn line(root: &Command, error: &Error, args: &[String]) -> String {
    let (command, path) = target(root, args);
    let help = format!("nothing ran; see {path} --help");
    let invalid = match error.get(ContextKind::InvalidArg) {
        Some(ContextValue::String(value)) => vec![value.clone()],
        Some(ContextValue::Strings(values)) => values.clone(),
        _ => Vec::new(),
    };
    match error.kind() {
        ErrorKind::UnknownArgument => {
            let unexpected = invalid.first().map_or("", String::as_str);
            if !unexpected.starts_with('-') && takes_body(command) {
                return format!(
                    "error: {path} takes no positional text and recorded nothing; pass the text with --body \"...\" or --body-file FILE"
                );
            }
            let suggestion = match error.get(ContextKind::SuggestedArg) {
                Some(ContextValue::String(value)) if useful(unexpected, value) => {
                    format!(" (did you mean {}?)", value.trim_matches('\''))
                }
                _ => String::new(),
            };
            format!("error: {path} has no argument {unexpected}{suggestion}; {help}")
        }
        ErrorKind::MissingRequiredArgument => {
            format!("error: {path} also needs {}; {help}", invalid.join(", "))
        }
        _ => {
            let first = error.to_string();
            let first = first.lines().next().unwrap_or("error: invalid arguments");
            format!("{}; {help}", first.trim_end_matches(':'))
        }
    }
}

/// The subcommand the arguments select, and its full name.
fn target<'a>(root: &'a Command, args: &[String]) -> (&'a Command, String) {
    let mut current = root;
    let mut path = vec![root.get_name().to_owned()];
    let mut values = args.iter();
    while let Some(arg) = values.next() {
        if let Some(next) = current.find_subcommand(arg) {
            path.push(next.get_name().to_owned());
            current = next;
        } else if current.has_subcommands() && arg.starts_with('-') {
            // Skip the value of an option given before the subcommand, such as --project SLUG.
            let name = arg.trim_start_matches('-');
            if !arg.contains('=')
                && current.get_arguments().any(|option| {
                    option.get_long() == Some(name) && option.get_action().takes_values()
                })
            {
                values.next();
            }
        } else {
            break;
        }
    }
    (current, path.join(" "))
}

fn takes_body(command: &Command) -> bool {
    command
        .get_arguments()
        .any(|arg| arg.get_long() == Some("body"))
}

/// A suggestion that only cuts the typed name short (`--to` for `--topic`) points elsewhere.
fn useful(unexpected: &str, suggested: &str) -> bool {
    let typed = unexpected.trim_start_matches('-');
    let offered = suggested.trim_start_matches('-').trim_matches('\'');
    !(typed.len() > offered.len() && typed.starts_with(offered))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closing(args: &[&str]) -> String {
        let root = crate::cli_parse::command();
        let error = root
            .clone()
            .try_get_matches_from([&["cj"], args].concat())
            .unwrap_err();
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        line(&root, &error, &args)
    }

    #[test]
    fn the_last_line_names_the_rejected_argument_and_the_command() {
        assert_eq!(
            closing(&[
                "add", "--kind", "gotcha", "--title", "T", "--body", "B", "--topic", "x"
            ]),
            "error: cj add has no argument --topic (did you mean --topics?); nothing ran; see cj add --help"
        );
        assert_eq!(
            closing(&["task", "add", "--title", "T", "--topic", "x"]),
            "error: cj task add has no argument --topic; nothing ran; see cj task add --help"
        );
        assert!(
            closing(&["--project", "p", "add", "--title", "T"])
                .contains("cj add also needs --kind <KIND>")
        );
        assert!(
            closing(&["log", "add", "--title", "Done", "What changed"])
                .starts_with("error: cj log add takes no positional text and recorded nothing")
        );
        assert!(
            closing(&["--json", "feedback", "add", "It failed"])
                .contains("cj feedback add takes no positional text")
        );
        assert!(
            closing(&["supersede", "12345678", "extra"])
                .starts_with("error: cj supersede has no argument extra")
        );
        assert!(
            closing(&["plan", "status", "12345678", "finished"])
                .starts_with("error: invalid value 'finished'")
        );
    }
}
