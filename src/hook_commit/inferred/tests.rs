use super::{Messages, messages};

fn read(command: &str) -> Option<Messages> {
    messages(command)
}

#[test]
fn literal_messages_are_read_from_every_commit_in_a_command() {
    let found = read(
        "git add -- a b && git commit -m 'fix(app): move it' && git -C ../other commit -am \"Second\nBody\" && git push origin HEAD",
    )
    .unwrap();
    assert_eq!(found.subjects, ["fix(app): move it", "Second"]);
    assert!(!found.unknown);
    assert_eq!(
        read("git commit --message=Plain").unwrap().subjects,
        ["Plain"]
    );
    assert_eq!(
        read("git commit -mAttached").unwrap().subjects,
        ["Attached"]
    );
    assert_eq!(
        read("git commit -m 'My change'; cj log add")
            .unwrap()
            .subjects,
        ["My change"]
    );
}

#[test]
fn messages_that_cannot_be_read_are_unknown_and_dry_runs_commit_nothing() {
    for command in [
        "git commit",
        "git commit -F message.txt",
        "git commit --amend --no-edit",
        "git commit -m \"$(cat <<'EOF'\nSubject\nEOF\n)\"",
    ] {
        let found = read(command).unwrap();
        assert!(found.unknown && found.subjects.is_empty(), "{command}");
    }
    assert_eq!(read("git commit --dry-run -m Nothing"), None);
    assert_eq!(read("git status && git log -1"), None);
}
