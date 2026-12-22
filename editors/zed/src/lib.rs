//! Twila in Zed: starts `twila lsp` and `twila dap`, and turns the test and
//! run tasks into debug sessions.

use zed_extension_api::{
    self as zed, DebugAdapterBinary, DebugConfig, DebugRequest, DebugScenario, DebugTaskDefinition,
    LanguageServerId, Result, StartDebuggingRequestArguments,
    StartDebuggingRequestArgumentsRequest, TaskTemplate, Worktree,
    serde_json::{Value, json},
    settings::LspSettings,
};

/// The adapter's name, as in extension.toml and debug.json.
const ADAPTER: &str = "Twila";

struct Twila;

/// The `twila` command: `lsp.twila.binary.path` in the settings, else the
/// one on the PATH.
fn twila(worktree: &Worktree) -> Result<String> {
    LspSettings::for_worktree("twila", worktree)
        .ok()
        .and_then(|s| s.binary)
        .and_then(|b| b.path)
        .or_else(|| worktree.which("twila"))
        .ok_or_else(|| {
            "can't find `twila`: install it (https://github.com/KwaminaWhyte/twila), or set \
             \"lsp\": { \"twila\": { \"binary\": { \"path\": \"/full/path/to/twila\", \
             \"arguments\": [\"lsp\"] } } } in Zed's settings"
                .into()
        })
}

/// A `twila test` or `twila dev --web` task as what `twila dap` launches.
fn launch_config(args: &[String], cwd: Option<&str>) -> Option<Value> {
    let (command, rest) = args.split_first()?;
    let mode = match command.as_str() {
        "test" => "test",
        "dev" if rest.iter().any(|a| a == "--web") => "web",
        _ => return None,
    };
    let mut config = json!({ "request": "launch", "mode": mode });
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--web" => {}
            "--filter" => config["filter"] = rest.next()?.as_str().into(),
            // `--ios`, `--mocks` and the rest: the debugger can't do those.
            flag if flag.starts_with('-') => return None,
            program => config["program"] = program.into(),
        }
    }
    if let Some(cwd) = cwd {
        config["cwd"] = cwd.into();
    }
    Some(config)
}

impl zed::Extension for Twila {
    fn new() -> Self {
        Twila
    }

    fn language_server_command(
        &mut self,
        _: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<zed::Command> {
        let binary = LspSettings::for_worktree("twila", worktree)
            .ok()
            .and_then(|s| s.binary);
        Ok(zed::Command {
            command: twila(worktree)?,
            args: binary
                .and_then(|b| b.arguments)
                .unwrap_or_else(|| vec!["lsp".into()]),
            env: worktree.shell_env(),
        })
    }

    fn get_dap_binary(
        &mut self,
        adapter: String,
        definition: DebugTaskDefinition,
        user_path: Option<String>,
        worktree: &Worktree,
    ) -> Result<DebugAdapterBinary, String> {
        if adapter != ADAPTER {
            return Err(format!("this extension has no debugger called {adapter}"));
        }
        let mut config: Value = zed::serde_json::from_str(&definition.config)
            .map_err(|e| format!("the debug configuration isn't JSON: {e}"))?;
        let root = worktree.root_path();
        let cwd = match config["cwd"].as_str() {
            Some(cwd) => cwd.to_string(),
            None => {
                config["cwd"] = root.as_str().into();
                root
            }
        };
        Ok(DebugAdapterBinary {
            command: Some(match user_path {
                Some(path) => path,
                None => twila(worktree)?,
            }),
            arguments: vec!["dap".into()],
            envs: worktree.shell_env(),
            cwd: Some(cwd),
            // None: Zed talks to it over stdin and stdout.
            connection: None,
            request_args: StartDebuggingRequestArguments {
                configuration: config.to_string(),
                request: StartDebuggingRequestArgumentsRequest::Launch,
            },
        })
    }

    fn dap_request_kind(
        &mut self,
        _: String,
        config: Value,
    ) -> Result<StartDebuggingRequestArgumentsRequest, String> {
        match config["request"].as_str() {
            None | Some("launch") => Ok(StartDebuggingRequestArgumentsRequest::Launch),
            Some(other) => Err(format!(
                "Twila's debugger starts the app itself: `\"request\": \"launch\"`, not \"{other}\""
            )),
        }
    }

    /// From the "Launch" form of Zed's new debug session window.
    fn dap_config_to_scenario(&mut self, config: DebugConfig) -> Result<DebugScenario, String> {
        let DebugRequest::Launch(launch) = config.request else {
            return Err("Twila's debugger can't attach to a running app".into());
        };
        let web = launch.args.iter().any(|a| a == "--web" || a == "web");
        let mut scenario = json!({
            "request": "launch",
            "program": launch.program,
            "mode": if web { "web" } else { "test" },
        });
        if let Some(i) = launch.args.iter().position(|a| a == "--filter")
            && let Some(filter) = launch.args.get(i + 1)
        {
            scenario["filter"] = filter.as_str().into();
        }
        if let Some(cwd) = launch.cwd {
            scenario["cwd"] = cwd.into();
        }
        Ok(DebugScenario {
            label: config.label,
            adapter: config.adapter,
            build: None,
            config: scenario.to_string(),
            tcp_connection: None,
        })
    }

    /// The tasks in languages/twila/tasks.json, debugged.
    fn dap_locator_create_scenario(
        &mut self,
        _: String,
        task: TaskTemplate,
        label: String,
        adapter: String,
    ) -> Option<DebugScenario> {
        if adapter != ADAPTER || task.command.rsplit('/').next() != Some("twila") {
            return None;
        }
        Some(DebugScenario {
            label,
            adapter,
            build: None,
            config: launch_config(&task.args, task.cwd.as_deref())?.to_string(),
            tcp_connection: None,
        })
    }
}

zed::register_extension!(Twila);
