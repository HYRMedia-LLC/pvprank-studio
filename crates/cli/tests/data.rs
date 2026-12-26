use serde_json::Value;
use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Command, Output},
};

const WILLPOWER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/willpower.json");

/// The CLI with an empty library. Each web request goes to a local port that counts it.
struct Cli {
    home: PathBuf,
    proxy: TcpListener,
}

impl Cli {
    fn new(name: &str) -> Self {
        let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        proxy.set_nonblocking(true).unwrap();
        Self { home, proxy }
    }

    fn command(&self, args: &[&str]) -> Command {
        let proxy = format!("http://{}", self.proxy.local_addr().unwrap());
        let mut command = Command::new(env!("CARGO_BIN_EXE_pvprank-studio"));
        command.args(args).env("PVPRANK_STUDIO_HOME", &self.home);
        for name in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY"] {
            command.env(name, &proxy).env(name.to_lowercase(), &proxy);
        }
        command.env_remove("NO_PROXY").env_remove("no_proxy");
        command
    }

    fn assert_no_request(&self) {
        assert!(self.proxy.accept().is_err(), "The CLI made a web request.");
    }
}

fn json(output: Output) -> Value {
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{errors}");
    assert_eq!(errors, "");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn offline_commands_use_the_built_in_data_without_a_request() {
    let cli = Cli::new("offline");
    let run = |args: &[&str]| {
        let mut command = cli.command(args);
        json(command.env("PVPRANK_STUDIO_OFFLINE", "1").output().unwrap())
    };
    let source: Value = serde_json::from_str(include_str!("../../../data/SOURCE.json")).unwrap();
    let data = run(&["data"]);
    assert_eq!(data["commit"], source["commit"]);
    assert_eq!(data["sameRanks"], Value::Null);
    let shields = run(&["shields", WILLPOWER]);
    assert_eq!(shields["source"]["dataSha256"], data["sha256"]);
    assert_eq!(shields["source"]["engine"], data["engine"]);
    cli.assert_no_request();
}

#[test]
fn history_returns_one_draft_only_for_an_exact_revision_id() {
    let cli = Cli::new("history-by-id");
    let run = |args: &[&str]| {
        cli.command(args)
            .env("PVPRANK_STUDIO_OFFLINE", "1")
            .output()
            .unwrap()
    };
    let charm = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/charm.json");
    assert_eq!(json(run(&["save", WILLPOWER])), "1");
    assert_eq!(json(run(&["save", charm, "--parent", "1"])), "2");
    let history = json(run(&["history"]));
    assert_eq!(history[0]["parent"], "1");
    assert_eq!(history[1]["id"], "1");
    assert_eq!(json(run(&["history", "1"])), history[1]["draft"]);
    assert_eq!(json(run(&["history", "2"])), history[0]["draft"]);
    for id in ["0", "01", "+1", " 1", "1.0", "3", "9223372036854775808"] {
        let result = run(&["history", id]);
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert_eq!(
            result.stderr,
            format!("Unknown revision {id}.\n").as_bytes()
        );
    }
    cli.assert_no_request();
}

#[test]
fn a_command_that_uses_no_game_data_makes_no_request() {
    let cli = Cli::new("history");
    let mut command = cli.command(&["history"]);
    let history = json(
        command
            .env_remove("PVPRANK_STUDIO_OFFLINE")
            .output()
            .unwrap(),
    );
    assert_eq!(history, Value::Array(vec![]));
    cli.assert_no_request();
}
