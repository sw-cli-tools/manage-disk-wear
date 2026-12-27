//! The session catalog from fixtures, and declarations against a
//! real tmux on a private socket (skipped where tmux is absent).

use std::process::Command;

use catalog_types::SessionAgent;
use session_catalog::declare::{Declaration, apply, merge, session_of};
use session_catalog::detect::detect;
use session_catalog::list::{list, parse};
use session_catalog::{Tmux, command};

const PANES: &str = include_str!("fixtures/list-panes.txt");
const PS: &str = include_str!("fixtures/ps-linux.txt");

fn text(value: &str) -> Option<String> {
    Some(value.to_string())
}

#[test]
fn detects_the_foreground_agent_and_its_model_flag() {
    assert_eq!(
        detect(PS, "/dev/pts/3"),
        Some(("claude".into(), text("fable-5")))
    );
    // A script run by node, with the short flag.
    assert_eq!(
        detect(PS, "/dev/pts/4"),
        Some(("codex".into(), text("gpt-y")))
    );
    // No model on the command line: the model is not known.
    assert_eq!(detect(PS, "/dev/pts/5"), Some(("opencode".into(), None)));
    assert_eq!(
        detect(PS, "/dev/pts/9"),
        Some(("aider".into(), text("sonnet-x")))
    );
    // Not an agent; an agent in the background; no such terminal;
    // a process without a terminal.
    assert_eq!(detect(PS, "/dev/pts/6"), None);
    assert_eq!(detect(PS, "/dev/pts/8"), None);
    assert_eq!(detect(PS, "/dev/pts/77"), None);
    assert_eq!(detect(PS, ""), None);
    assert_eq!(detect(PS, "?"), None);
    assert_eq!(detect("", "/dev/pts/3"), None);
    assert_eq!(detect("pts/3 S+\npts/3\n\n", "/dev/pts/3"), None);
    // A flag is not a model name.
    assert_eq!(
        detect("pts/1 S+ claude --model --continue", "pts/1"),
        Some(("claude".into(), None))
    );
    assert_eq!(
        detect("pts/1 S+ claude -m", "pts/1"),
        Some(("claude".into(), None))
    );
}

#[test]
fn detects_on_macos_terminal_names() {
    let ps = include_str!("fixtures/ps-macos.txt");
    assert_eq!(
        detect(ps, "/dev/ttys010"),
        Some(("claude".into(), text("sonnet")))
    );
    assert_eq!(
        detect(ps, "/dev/ttys014"),
        Some(("codex".into(), text("gpt-5")))
    );
    assert_eq!(
        detect(ps, "/dev/ttys015"),
        Some(("opencode".into(), text("anthropic/claude-sonnet-4")))
    );
    // Gemini is a node script; node re-executes itself with flags
    // first, so the first foreground line is the one that names it.
    assert_eq!(
        detect(ps, "/dev/ttys016"),
        Some(("gemini".into(), text("gemini-2.5-pro")))
    );
    // An idle shell, and a terminal with no process at all.
    assert_eq!(detect(ps, "/dev/ttys013"), None);
    assert_eq!(detect(ps, "/dev/ttys099"), None);
}

#[test]
fn declared_beats_detected_field_by_field() {
    let none: [Option<String>; 5] = Default::default();
    assert_eq!(merge(none.clone(), None), None);
    let seen = Some(("claude".to_string(), text("fable-5")));
    let detected = merge(none.clone(), seen.clone()).expect("detected");
    assert_eq!(
        (detected.cli, detected.model, detected.declared),
        (text("claude"), text("fable-5"), false)
    );

    // Only a note declared: the rest is still detected.
    let noted = merge([None, None, None, None, text("mine")], seen.clone()).expect("agent");
    assert_eq!(
        (noted.cli, noted.model, noted.note, noted.declared),
        (text("claude"), text("fable-5"), text("mine"), true)
    );

    // A declared model wins over the flag.
    let model = merge([None, text("opus-9"), None, None, None], seen.clone()).expect("agent");
    assert_eq!((model.cli, model.model), (text("claude"), text("opus-9")));

    // A declared CLI that is not the one running: the running
    // CLI's model says nothing about it.
    let other = merge([text("codex"), None, None, None, None], seen).expect("agent");
    assert_eq!(
        (other.cli, other.model, other.declared),
        (text("codex"), None, true)
    );
}

#[test]
fn sessions_carry_their_agents() {
    let sessions = parse(PANES, PS);
    let names: Vec<_> = sessions.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["agent", "codex", "local", "odd", "plain"]);

    // The active pane of the active window, and what runs there.
    let agent = &sessions[0];
    assert_eq!((agent.attached, agent.windows), (1, 2));
    assert_eq!(
        (agent.cwd.as_deref(), agent.command.as_deref()),
        (Some("/home/u/proj"), Some("claude"))
    );
    let detected = SessionAgent {
        cli: text("claude"),
        model: text("fable-5"),
        ..Default::default()
    };
    assert_eq!(agent.agent, Some(detected));

    // CLI detected (node running codex.js); model, provider,
    // place and note declared.
    let codex = sessions[1].agent.clone().expect("agent");
    assert_eq!(codex.cli, text("codex"));
    assert_eq!(
        (codex.model, codex.provider, codex.runs_on),
        (text("gpt-x"), text("ChatGPT"), text("cloud"))
    );
    assert_eq!((codex.note, codex.declared), (text("spike on auth"), true));

    let local = sessions[2].agent.clone().expect("agent");
    assert_eq!(
        (local.model, local.runs_on, local.declared),
        (text("qwen4"), text("beast48"), true)
    );

    // A path holding the separator; nothing known about the agent.
    assert_eq!(sessions[3].cwd.as_deref(), Some("/home/u/a~|~b"));
    assert_eq!(
        (sessions[3].command.as_deref(), sessions[3].agent.clone()),
        (Some("vim"), None)
    );
    assert_eq!(
        (sessions[4].cwd.clone(), sessions[4].agent.clone()),
        (None, None)
    );
    assert!(parse("", PS).is_empty());

    let table = command::table(&catalog_types::SessionList {
        tmux: true,
        terminals: false,
        sessions,
    });
    let rows: Vec<&str> = table.lines().collect();
    assert!(rows[0].starts_with("SESSION"), "{table}");
    assert!(
        rows[1].contains("claude") && rows[1].contains("detected"),
        "{table}"
    );
    assert!(
        rows[2].contains("ChatGPT") && rows[2].contains("declared"),
        "{table}"
    );
    assert!(
        rows[4].contains("unknown") && rows[4].contains(" - "),
        "{table}"
    );
}

#[test]
fn declarations_are_checked() {
    let ok = Declaration {
        cli: text(" claude "),
        model: text(""),
        note: text("two words"),
        ..Default::default()
    };
    assert_eq!(
        ok.fields(),
        Ok([text("claude"), None, None, None, text("two words")])
    );
    for bad in ["a\nb", "x~|~y", &"m".repeat(81)] {
        let declaration = Declaration {
            model: text(bad),
            ..Default::default()
        };
        assert!(declaration.fields().is_err(), "{bad:?}");
    }
    let long_note = Declaration {
        note: text(&"n".repeat(200)),
        ..Default::default()
    };
    assert!(long_note.fields().is_ok());
    let unknown: Result<Declaration, _> = serde_json::from_str(r#"{"cli":"claude","modle":"x"}"#);
    assert!(
        unknown.is_err(),
        "a misspelled field is refused, not dropped"
    );
}

#[test]
fn a_declaration_is_stored_on_the_tmux_session_and_replaced_whole() {
    let tmux = Tmux {
        program: "tmux".into(),
        socket: Some(format!("session-catalog-test-{}", std::process::id())),
    };
    if !Command::new("tmux")
        .arg("-V")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("skipped: no tmux");
        return;
    }
    let started = tmux
        .command()
        .args(["new-session", "-d", "-s", "work", "-c", "/", "sleep", "60"])
        .status();
    assert!(started.is_ok_and(|s| s.success()));
    tmux.command()
        .args(["new-session", "-d", "-s", "work2", "-c", "/", "sleep", "60"])
        .status()
        .expect("second session");

    let first = Declaration {
        cli: text("claude"),
        model: text("fable-5"),
        provider: text("Claude"),
        runs_on: text("cloud"),
        note: text("it's \"quoted\" #{pane_id}"),
    };
    let outcome = apply(&tmux, "work", &first);
    let listed = list(&tmux);
    let second = Declaration {
        model: text("opus-9"),
        ..Default::default()
    };
    let replaced = apply(&tmux, "work", &second).map(|()| list(&tmux));
    let cleared = apply(&tmux, "work", &Declaration::default()).map(|()| list(&tmux));
    let missing = apply(&tmux, "wor", &first);
    // The session a pane belongs to, as `fleetctl declare` finds it.
    let pane = tmux
        .command()
        .args(["display-message", "-p", "-t", "=work2:", "#{pane_id}"])
        .output()
        .expect("pane id");
    let pane = String::from_utf8_lossy(&pane.stdout).trim().to_string();
    let socket = tmux.socket.clone().expect("socket");
    let mine = session_of(&tmux, &format!("/tmp/tmux-0/{socket},123,0"), &pane);
    let elsewhere = session_of(&tmux, "/tmp/tmux-0/default,123,0", &pane);
    let outside = [
        session_of(&tmux, "", &pane),
        session_of(&tmux, &format!("/tmp/tmux-0/{socket},1,0"), ""),
    ];
    let _ = tmux.command().arg("kill-server").status();

    assert_eq!(outcome, Ok(()));
    assert!(listed.tmux);
    let work = listed
        .sessions
        .iter()
        .find(|s| s.name == "work")
        .expect("work")
        .agent
        .clone()
        .expect("agent");
    assert_eq!(
        (work.cli, work.model, work.provider, work.runs_on),
        (
            text("claude"),
            text("fable-5"),
            text("Claude"),
            text("cloud")
        )
    );
    assert_eq!(
        (work.note, work.declared),
        (text("it's \"quoted\" #{pane_id}"), true)
    );
    let untouched = listed
        .sessions
        .iter()
        .find(|s| s.name == "work2")
        .expect("work2");
    assert_eq!(
        untouched.agent, None,
        "a declaration stays on its own session"
    );

    let replaced = replaced.expect("replaced");
    let work = replaced
        .sessions
        .iter()
        .find(|s| s.name == "work")
        .expect("work")
        .agent
        .clone()
        .expect("agent");
    assert_eq!(
        work,
        SessionAgent {
            model: text("opus-9"),
            declared: true,
            ..Default::default()
        }
    );
    let cleared = cleared.expect("cleared");
    assert_eq!(
        cleared
            .sessions
            .iter()
            .find(|s| s.name == "work")
            .expect("work")
            .agent,
        None
    );
    assert!(
        missing
            .expect_err("a prefix is not a session")
            .contains("no tmux session")
    );

    assert_eq!(mine.as_deref(), Ok("work2"));
    assert!(
        elsewhere
            .expect_err("another server")
            .contains("not the one")
    );
    assert!(
        outside
            .iter()
            .all(|r| r.as_ref().is_err_and(|why| why.contains("--session")))
    );

    let absent = Tmux {
        program: "/nonexistent/tmux".into(),
        socket: None,
    };
    assert_eq!(list(&absent), catalog_types::SessionList::default());
    assert!(apply(&absent, "work", &first).is_err());
}
