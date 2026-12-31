//! Scenario automation for the real client.
//!
//! `cc_client --script <file.ron> [--out <dir>] [--visible]` launches the game with the scenario's
//! own `args` (the same plugins as any launch), plays its steps as a player would, writes PNGs and
//! `report.json` to the output dir, and exits 0 only if every step passed. Exit codes:
//! 0 pass, 1 a step failed or the scenario timed out, 2 bad command line or scenario file,
//! 3 the watchdog ended a stuck process, 101 a panic. `scripts/run_scenario.sh` wraps this.
//! The scenario format is in [`scenario`]; conditions are in [`conditions`].

pub mod conditions;
pub mod report;
pub mod runner;
pub mod scenario;
mod timing;
#[cfg(feature = "native")]
pub mod strait_autopilot;

use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{PresentMode, WindowResolution};

use crate::renderer::ground::detail::Detail;
use crate::renderer::screenshot::ScreenshotConfig;
use scenario::Scenario;

pub const EXIT_FAIL: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_HUNG: i32 = 3;

/// What the command line asked for: the args that pick the game mode, and a scenario if any.
pub struct Launch {
    /// The args demo and mission parsing should read: the scenario's `args` (after the program
    /// name) under `--script`, else the process args.
    pub args: Vec<String>,
    script: Option<ScriptRun>,
}

struct ScriptRun {
    file: PathBuf,
    name: String,
    scenario: Scenario,
    out_dir: PathBuf,
    visible: bool,
}

impl Launch {
    /// Parses the process args. Exits with code 2 on a bad `--script` line or scenario file.
    pub fn from_env() -> Self {
        let launch = Self::parse(std::env::args().collect(), &workspace_root())
            .and_then(|l| l.prepare_output().map(|()| l));
        match launch {
            Ok(launch) => launch,
            Err(e) => {
                eprintln!("cc_client: {e}");
                std::process::exit(EXIT_USAGE);
            }
        }
    }

    fn parse(args: Vec<String>, root: &Path) -> Result<Self, String> {
        let mut script = None;
        let mut out = None;
        let mut visible = false;
        let mut rest = args.iter().skip(1);
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                "--script" => script = Some(rest.next().ok_or("--script needs a file")?),
                "--out" => out = Some(rest.next().ok_or("--out needs a directory")?),
                "--visible" => visible = true,
                _ => {}
            }
        }
        let Some(file) = script else {
            if out.is_some() || visible {
                return Err("--out and --visible only apply with --script".into());
            }
            return Ok(Self { args, script: None });
        };
        let file = absolute(Path::new(file));
        let scenario = Scenario::load(&file)?;
        let name = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "scenario".into());
        let out_dir = match out {
            Some(dir) => absolute(Path::new(dir)),
            None => root.join("target").join("scenario-out").join(&name),
        };
        let mut launch_args = vec![args.first().cloned().unwrap_or_default()];
        launch_args.extend(scenario.args.iter().cloned());
        Ok(Self {
            args: launch_args,
            script: Some(ScriptRun {
                file,
                name,
                scenario,
                out_dir,
                visible,
            }),
        })
    }

    /// Creates the output dir, clears what an earlier run left in it, and points `HOME` inside it
    /// so a scenario's campaign saves (`~/.clawed_command/`) never touch the operator's save.
    fn prepare_output(&self) -> Result<(), String> {
        let Some(run) = &self.script else {
            return Ok(());
        };
        let home = run.out_dir.join(".scenario-home");
        std::fs::create_dir_all(&run.out_dir)
            .map_err(|e| format!("cannot create {}: {e}", run.out_dir.display()))?;
        let entries = std::fs::read_dir(&run.out_dir)
            .map_err(|e| format!("cannot read {}: {e}", run.out_dir.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let stale = path.extension().is_some_and(|x| x == "png")
                || path.file_name().is_some_and(|n| n == "report.json");
            if stale {
                let _ = std::fs::remove_file(&path);
            }
        }
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home)
            .map_err(|e| format!("cannot create {}: {e}", home.display()))?;
        // SAFETY: called from `main` before the app starts any thread.
        unsafe { std::env::set_var("HOME", &home) };
        if !run.scenario.voice_files.is_empty() {
            let root = workspace_root();
            let files: Vec<String> = run
                .scenario
                .voice_files
                .iter()
                .map(|f| root.join(f).display().to_string())
                .collect();
            // SAFETY: as above; the voice plugin reads these when the app is built.
            unsafe {
                std::env::set_var("CC_VOICE_INPUT", format!("file:{}", files.join(",")));
                std::env::set_var("CC_VOICE_INPUT_DELAY", run.scenario.voice_delay_secs.to_string());
            }
        }
        Ok(())
    }

    /// True for a `--script` run without `--visible`: the game must not show a window or take
    /// focus (see `crate::background`).
    pub fn runs_hidden(&self) -> bool {
        self.script.as_ref().is_some_and(|run| !run.visible)
    }

    /// Hidden by default under `--script`, a fixed 1280x720 at scale 1 (so PNGs are 1280x720 on
    /// any display), never takes focus, and no vsync, so fixed-step runs go as fast as they render.
    pub fn configure_window(&self, window: &mut Window) {
        if let Some(run) = &self.script {
            window.visible = run.visible;
            window.focused = false;
            window.resolution = WindowResolution::new(1280, 720).with_scale_factor_override(1.0);
            window.present_mode = PresentMode::AutoNoVsync;
        }
    }

    /// Adds [`ExitPlugin`] and, under `--script`, the scenario runner. Call after every other
    /// plugin is added.
    pub fn install(self, app: &mut App) {
        app.add_plugins(ExitPlugin);
        let Some(run) = self.script else {
            return;
        };
        eprintln!(
            "[scenario] {} ({}) -> {}",
            run.name,
            run.file.display(),
            run.out_dir.display()
        );
        if let Some(dt) = run.scenario.fixed_dt {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                dt,
            )));
        }
        if let Some(mut shots) = app.world_mut().get_resource_mut::<ScreenshotConfig>() {
            shots.output_dir = run.out_dir.clone();
        }
        // A scenario's pictures must not depend on how busy the machine is.
        if let Some(mut detail) = app.world_mut().get_resource_mut::<Detail>() {
            detail.watching = false;
        }
        let report = runner::new_report(&run.name, &run.file, &self.args, &run.out_dir);
        runner::spawn_watchdog(report.clone(), run.out_dir.clone(), run.scenario.timeout_secs);
        runner::install_panic_hook(report.clone(), run.out_dir.clone());
        app.insert_resource(runner::Runner::new(run.scenario, run.out_dir, report))
            .init_resource::<runner::CapturedShots>()
            .add_systems(PreUpdate, runner::drive.before(InputSystems))
            .add_systems(PostUpdate, runner::clear_injected_cursor)
            .add_plugins(timing::TimingPlugin);
        #[cfg(feature = "native")]
        strait_autopilot::install(app);
    }
}

/// Ends the process as soon as anything sends `AppExit` (a finished scenario, the last window
/// closing), with its exit code. Letting winit shut down instead can hang on macOS: its
/// `exiting()` handler calls `World::clear_all`, whose `RenderAppChannels` drop blocks until the
/// render thread hands the render world back, while the render thread can be waiting for the
/// main thread to run `create_surfaces` (a main-thread system on macOS).
pub struct ExitPlugin;

impl Plugin for ExitPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Last, exit_process_on_app_exit);
    }
}

fn exit_process_on_app_exit(mut exits: MessageReader<AppExit>) {
    let codes: Vec<i32> = exits.read().map(exit_code).collect();
    if codes.is_empty() {
        return;
    }
    let code = codes.iter().copied().find(|&c| c != 0).unwrap_or(0);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    std::process::exit(code);
}

pub fn exit_code(exit: &AppExit) -> i32 {
    match exit {
        AppExit::Success => 0,
        AppExit::Error(code) => i32::from(code.get()),
    }
}

/// The workspace root, from this crate's manifest dir at build time.
pub fn workspace_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().unwrap_or(root)
}

fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn without_script_the_process_args_pass_through() {
        let l = Launch::parse(args(&["cc", "--demo", "canyon", "2"]), Path::new("/repo")).unwrap();
        assert_eq!(l.args, args(&["cc", "--demo", "canyon", "2"]));
        assert!(l.script.is_none());
        assert!(Launch::parse(args(&["cc", "--visible"]), Path::new("/repo")).is_err());
    }

    #[test]
    fn script_args_replace_the_process_args() {
        let dir = std::env::temp_dir().join(format!("cc_launch_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("smoke_x.ron");
        std::fs::write(&file, r#"(args: ["--demo", "dream", "office"], steps: [Log("hi")])"#)
            .unwrap();
        let file_arg = file.display().to_string();

        let l = Launch::parse(
            args(&["cc", "--demo", "canyon", "--script", &file_arg, "--visible"]),
            Path::new("/repo"),
        )
        .unwrap();
        assert_eq!(l.args, args(&["cc", "--demo", "dream", "office"]));
        let run = l.script.as_ref().unwrap();
        assert_eq!(run.name, "smoke_x");
        assert!(run.visible);
        assert_eq!(run.out_dir, Path::new("/repo/target/scenario-out/smoke_x"));

        let l = Launch::parse(
            args(&["cc", "--script", &file_arg, "--out", "/tmp/o"]),
            Path::new("/repo"),
        )
        .unwrap();
        assert_eq!(l.script.unwrap().out_dir, Path::new("/tmp/o"));

        let missing = Launch::parse(args(&["cc", "--script", "/no/such.ron"]), Path::new("/r"));
        assert!(missing.err().unwrap().contains("cannot read"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
