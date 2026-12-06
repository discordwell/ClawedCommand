//! `report.json`: what each step did, so a reader can tell why a run passed or failed without
//! rerunning it.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunResult {
    Running,
    Pass,
    /// A step failed or the scenario ran out of time.
    Fail,
    /// The main loop stopped advancing; the watchdog ended the process.
    Hung,
    Panic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pass,
    Fail,
    NotRun,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// One line: result, scenario name and, on failure, the failing step and why.
    pub summary: String,
    pub scenario: String,
    pub file: String,
    pub args: Vec<String>,
    pub out_dir: String,
    pub result: RunResult,
    pub exit_code: Option<i32>,
    pub frames: u64,
    pub game_secs: f64,
    pub wall_secs: f64,
    pub failure: Option<Failure>,
    pub steps: Vec<StepRecord>,
    pub screenshots: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    pub step: Option<usize>,
    pub message: String,
    pub observed: Option<String>,
    pub screenshot: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StepRecord {
    pub index: usize,
    pub step: String,
    pub status: StepStatus,
    pub start_frame: u64,
    pub end_frame: u64,
    /// Game seconds since launch when the step ended.
    pub game_secs: f64,
    /// Wall seconds since launch when the step ended.
    pub wall_secs: f64,
    /// Game seconds the step took.
    pub took_game_secs: f64,
    pub detail: String,
    pub observed: Option<String>,
    pub screenshot: Option<String>,
}

/// The report, shared with the watchdog thread and the panic hook so either can write it.
pub type SharedReport = Arc<Mutex<Report>>;

impl Report {
    pub fn new(scenario: &str, file: &Path, args: &[String], out_dir: &Path) -> Self {
        Self {
            summary: format!("RUNNING {scenario}"),
            scenario: scenario.to_string(),
            file: file.display().to_string(),
            args: args.to_vec(),
            out_dir: out_dir.display().to_string(),
            result: RunResult::Running,
            exit_code: None,
            frames: 0,
            game_secs: 0.0,
            wall_secs: 0.0,
            failure: None,
            steps: Vec::new(),
            screenshots: Vec::new(),
        }
    }

    /// Marks the run finished and writes the one-line summary.
    pub fn finish(&mut self, result: RunResult, exit_code: i32, failure: Option<Failure>) {
        self.result = result;
        self.exit_code = Some(exit_code);
        let label = format!("{result:?}").to_uppercase();
        self.summary = match &failure {
            None => format!("{label} {}", self.scenario),
            Some(f) => {
                let at = f.step.map(|i| format!(" at step {i}")).unwrap_or_default();
                let observed = f
                    .observed
                    .as_ref()
                    .map(|o| format!(" (observed: {o})"))
                    .unwrap_or_default();
                format!("{label} {}{at}: {}{observed}", self.scenario, f.message)
            }
        };
        self.failure = failure;
    }

    pub fn write(&self, out_dir: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(out_dir.join("report.json"), json + "\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_names_the_failing_step_and_observed_value() {
        let mut r = Report::new("smoke", Path::new("/s.ron"), &[], Path::new("/out"));
        r.finish(
            RunResult::Fail,
            1,
            Some(Failure {
                step: Some(4),
                message: "condition still false after 5 game s".into(),
                observed: Some("phase=Briefing".into()),
                screenshot: None,
            }),
        );
        assert_eq!(
            r.summary,
            "FAIL smoke at step 4: condition still false after 5 game s (observed: phase=Briefing)"
        );
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.starts_with("{\"summary\":"), "{json}");
        assert!(json.contains("\"result\":\"fail\""), "{json}");

        let mut ok = Report::new("smoke", Path::new("/s.ron"), &[], Path::new("/out"));
        ok.finish(RunResult::Pass, 0, None);
        assert_eq!(ok.summary, "PASS smoke");
    }
}
