use super::Identifiers;

fn sample() -> Identifiers {
    Identifiers::new(
        vec![
            "/home/ada/Developer/lab-tools".into(),
            "/home/ada/Developer/lab-tools-main".into(),
        ],
        Some("/home/ada".into()),
        Some("github.com/ada-labs/lab-tools".into()),
        Some("ada-labs-lab-tools".into()),
        Some("ada-workstation".into()),
        Some("ada".into()),
    )
    .with_workspace("ada-lab")
}

#[test]
fn replaces_paths_remotes_accounts_and_machines() {
    let (text, count) = sample().scrub(
        "In /home/ada/Developer/lab-tools-main/src and /home/ada/Developer/lab-tools/README.md \
         on ada-workstation, Ada's ~/.config at /home/ada/.config, remote \
         git@github.com:ada-labs/lab-tools.git, project ada-labs-lab-tools, mail ada@example.test, \
         page https://app.example/t/ada-lab/tasks and /api/v1/tenants/ada-lab/feedback",
    );
    assert_eq!(
        text,
        "In <repo>/src and <repo>/README.md on <host>, <user>'s ~/.config at ~/.config, remote \
         git@github.com:<repository>.git, project <project>, mail <email>, \
         page https://app.example/t/<workspace>/tasks and /api/v1/tenants/<workspace>/feedback"
    );
    assert_eq!(count, 10);
}

#[test]
fn keeps_ordinary_words_and_generic_accounts() {
    let identifiers = Identifiers::new(
        vec![],
        None,
        None,
        None,
        Some("localhost".into()),
        Some("root".into()),
    );
    let (text, count) =
        identifiers.scrub("The root cause shows on localhost; adapters and readable output stay.");
    assert_eq!(
        text,
        "The root cause shows on localhost; adapters and readable output stay."
    );
    assert_eq!(count, 0);
    let (text, _) = sample().scrub("Adapters read the lab-tools-ish data; ADA reviewed it.");
    assert_eq!(
        text,
        "Adapters read the lab-tools-ish data; <user> reviewed it."
    );
}

#[test]
fn replacement_labels_are_literal_text() {
    let identifiers = Identifiers::new(vec!["/w/$1".into()], None, None, None, None, None);
    assert_eq!(identifiers.scrub("see /w/$1/x").0, "see <repo>/x");
}
