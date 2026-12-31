//! The update steps in order, and the one update a node runs at a
//! time, whose last report is kept on disk across the restart that
//! follows it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::steps::{build, clean_tree, pull, stage};
use crate::types::{Outcome, Report, Settings};

/// Now, for a report.
fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// Update this node: check, pull, build, stage. Blocking; minutes
/// when there is something to build. `current` changes only in the
/// last step, and only when every step before it worked.
pub fn update(settings: &Settings) -> Report {
    let mut report = Report {
        outcome: Outcome::Running,
        started: now(),
        finished: None,
        old: None,
        new: None,
        steps: Vec::new(),
        error: None,
    };
    let current = settings.install.join("current");
    report.old = std::fs::read_link(&current)
        .ok()
        .map(|p| p.display().to_string());
    let result = (|| {
        clean_tree(&settings.git, &settings.repo)?;
        let (before, after) = pull(&settings.git, &settings.repo)?;
        report.steps.push(match before == after {
            true => format!("pulled: already at {after}"),
            false => format!("pulled: {before} to {after}"),
        });
        let version = format!("{}-{after}", env!("CARGO_PKG_VERSION"));
        report.new = Some(version.clone());
        if report.old.as_deref() == Some(version.as_str()) {
            report.steps.push(format!("{version} is already current"));
            return Ok(Outcome::Current);
        }
        // Commits since the running build that touch no code (another
        // node's config, docs, step records) need no build or restart.
        let running = report.old.as_deref().and_then(crate::version::commit_of);
        if let Some(running) = running
            .filter(|r| !crate::version::code_changed(&settings.git, &settings.repo, r, &after))
        {
            report
                .steps
                .push(format!("no code changed since {running}: nothing to build"));
            report.new = report.old.clone();
            return Ok(Outcome::Current);
        }
        let binary = build(&settings.cargo, &settings.repo)?;
        report.steps.push(format!("built {}", binary.display()));
        stage(&binary, &settings.install, &version)?;
        report
            .steps
            .push(format!("staged {version} and made it current"));
        Ok(Outcome::Updated)
    })();
    match result {
        Ok(outcome) => report.outcome = outcome,
        Err(why) => {
            report.outcome = Outcome::Failed;
            report.error = Some(why);
        }
    }
    report.finished = Some(now());
    report
}

/// The update of a node manager: at most one at a time.
#[derive(Clone, Default)]
pub struct Job {
    last: Arc<Mutex<Option<Report>>>,
    file: Option<PathBuf>,
}

impl Job {
    /// A job whose reports are kept in `file`; the one kept there by
    /// the run before (the update that restarted this one) is shown
    /// until the next update.
    pub fn kept_in(file: &Path) -> Self {
        let kept = std::fs::read_to_string(file)
            .ok()
            .and_then(|text| toml::from_str(&text).ok());
        Self {
            last: Arc::new(Mutex::new(kept)),
            file: Some(file.to_path_buf()),
        }
    }

    /// The latest report, if any.
    pub fn last(&self) -> Option<Report> {
        self.last.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Start an update on its own thread; `done` gets its report when
    /// it ends. Refused (with the running report) while one runs.
    pub fn start(
        &self,
        settings: Settings,
        done: impl FnOnce(&Report) + Send + 'static,
    ) -> Result<Report, Box<Report>> {
        let mut slot = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(running) = slot.as_ref().filter(|r| r.outcome == Outcome::Running) {
            return Err(Box::new(running.clone()));
        }
        let running = Report {
            outcome: Outcome::Running,
            started: now(),
            finished: None,
            old: None,
            new: None,
            steps: Vec::new(),
            error: None,
        };
        *slot = Some(running.clone());
        drop(slot);
        let job = self.clone();
        std::thread::spawn(move || {
            let report = update(&settings);
            if let Some(file) = &job.file {
                // Losing the kept copy only loses the report after a restart.
                let _ = toml::to_string(&report).map(|text| std::fs::write(file, text));
            }
            *job.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(report.clone());
            done(&report);
        });
        Ok(running)
    }
}
