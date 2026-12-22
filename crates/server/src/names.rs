//! What the reports and the dashboard call projects and models.

use std::collections::HashMap;

use agent_dashboard_core::agent::{Agent, Plan};
use agent_dashboard_core::history::{History, ProjectKey, StoredProject};
use agent_dashboard_core::worktree::capital_drive;

use crate::app::App;
use crate::protocol::{Project, Worktree};

/// What reports call the history's projects, and which project each of its folders counts with.
#[derive(Debug, Clone, Default)]
pub struct Names {
    projects: HashMap<ProjectKey, Project>,
    /// The folders whose sessions count with another project, by the project of their own.
    joined: HashMap<ProjectKey, OwnFolder>,
}

/// A folder whose sessions count with another project.
#[derive(Debug, Clone)]
struct OwnFolder {
    /// The folder that holds its transcripts.
    id: String,
    /// The project it counts with.
    counts_with: ProjectKey,
    /// The git worktree it is; none for the project's own folder under a small drive letter.
    worktree: Option<Worktree>,
}

impl Names {
    /// A project is called by the last part of its working folder, with as many parts before it
    /// as tell it apart from every other project's, or else its transcript folder.
    #[must_use]
    pub fn of(history: &History) -> Self {
        Self::of_projects(history.projects().unwrap_or_default())
    }

    fn of_projects(stored: Vec<StoredProject>) -> Self {
        let (own, joined): (Vec<_>, Vec<_>) = stored
            .into_iter()
            .partition(|project| project.counts_with.is_none());
        let names = short_names(
            &own.iter()
                .map(|project| project.path.as_deref())
                .collect::<Vec<_>>(),
        );
        let projects: HashMap<ProjectKey, Project> = own
            .into_iter()
            .zip(names)
            .map(|(project, name)| {
                let id = project.transcript_folder;
                let name = name.unwrap_or_else(|| id.clone());
                let path = project.path;
                (project.key, Project { id, name, path })
            })
            .collect();
        let joined = joined
            .into_iter()
            .filter_map(|project| {
                let counts_with = project.counts_with?;
                let path = project.path.unwrap_or_default();
                let path = capital_drive(&path).unwrap_or(path);
                let whole = projects
                    .get(&counts_with)
                    .and_then(|with| with.path.as_deref());
                let own = OwnFolder {
                    id: project.transcript_folder,
                    counts_with,
                    worktree: (whole != Some(path.as_str())).then(|| Worktree {
                        name: worktree_name(&path),
                        path,
                    }),
                };
                Some((project.key, own))
            })
            .collect();
        Self { projects, joined }
    }

    /// The project with `key`; an unnamed one for a project the history does not hold.
    #[must_use]
    pub fn project(&self, key: ProjectKey) -> Project {
        self.projects.get(&key).cloned().unwrap_or_default()
    }

    /// What the project with `key` is called.
    #[must_use]
    pub fn name(&self, key: ProjectKey) -> &str {
        self.projects
            .get(&key)
            .map(|project| project.name.as_str())
            .unwrap_or_default()
    }

    /// Every project, in no order.
    pub fn projects(&self) -> impl Iterator<Item = &Project> {
        self.projects.values()
    }

    /// The project with `id`, or the one that a folder with that id counts with.
    #[must_use]
    pub fn with_id(&self, id: &str) -> Option<ProjectKey> {
        self.projects
            .iter()
            .find(|(_, project)| project.id == id)
            .map(|(key, _)| *key)
            .or_else(|| {
                self.joined
                    .values()
                    .find(|own| own.id == id)
                    .map(|own| own.counts_with)
            })
    }

    /// The git worktree that `folder`, the project of a session's own folder, is, if it is one.
    #[must_use]
    pub fn worktree(&self, folder: ProjectKey) -> Option<&Worktree> {
        self.joined.get(&folder)?.worktree.as_ref()
    }

    /// The folder that holds the transcripts of the sessions that ran in `folder`.
    #[must_use]
    pub fn transcript_folder(&self, folder: ProjectKey) -> &str {
        self.joined
            .get(&folder)
            .map(|own| own.id.as_str())
            .or_else(|| {
                self.projects
                    .get(&folder)
                    .map(|project| project.id.as_str())
            })
            .unwrap_or_default()
    }
}

/// What a git worktree is called: the folder in the place worktrees are kept, for a folder in or
/// inside one, and otherwise the folder's own name.
fn worktree_name(path: &str) -> String {
    let parts: Vec<&str> = path
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    parts
        .iter()
        .position(|part| matches!(*part, "worktrees" | ".worktrees"))
        .and_then(|place| parts.get(place + 1))
        .or(parts.last())
        .map(|name| (*name).to_owned())
        .unwrap_or_default()
}

/// Each folder's last part, with as many parts before it as tell it apart from the others. Two
/// projects of one folder, such as before and after a move, are named alike, since no part can
/// tell them apart.
fn short_names(paths: &[Option<&str>]) -> Vec<Option<String>> {
    let parts: Vec<Vec<&str>> = paths
        .iter()
        .map(|path| {
            path.map_or_else(Vec::new, |path| {
                path.trim_end_matches(['/', '\\'])
                    .rsplit(['/', '\\'])
                    .collect()
            })
        })
        .collect();
    parts
        .iter()
        .enumerate()
        .map(|(index, own)| {
            if own.is_empty() {
                return None;
            }
            let mut count = 1;
            while count < own.len()
                && parts.iter().enumerate().any(|(other, theirs)| {
                    other != index && theirs != own && theirs.get(..count) == own.get(..count)
                })
            {
                count += 1;
            }
            let mut name: Vec<&str> = own[..count].to_vec();
            name.reverse();
            Some(name.join("/"))
        })
        .collect()
}

/// A model's short name, such as `Opus 5.5`: the price table's, or else the one its agent
/// records, such as Copilot CLI's `GPT-6 Luna`, or else its id.
///
/// Copilot's id for a model that Claude Code also uses, such as `claude-opus-5.5` beside
/// `claude-opus-5-5`, is named with Copilot, `Opus 5.5, Copilot`, under both Copilot agents, so
/// that Copilot's charges and Claude Code's estimates never share a name.
#[must_use]
pub fn model_name(app: &App, model: &str) -> String {
    model_name_from(
        |id| app.prices.model_name(id),
        app.model_names.get(model).map(String::as_str),
        model,
    )
}

/// A model's name under its agent's heading: without the `, Copilot` that tells a Copilot model
/// apart from Claude Code's of the same name, which the heading already says.
#[must_use]
pub fn name_under(agent: Agent, name: &str) -> &str {
    match agent.plan() {
        Plan::Copilot => name.strip_suffix(COPILOT_SUFFIX).unwrap_or(name),
        Plan::Claude => name,
    }
}

/// What a Copilot model's name ends with where Claude Code's has the same name.
const COPILOT_SUFFIX: &str = ", Copilot";

fn model_name_from<'a>(
    priced: impl Fn(&str) -> Option<&'a str>,
    recorded: Option<&str>,
    model: &str,
) -> String {
    let short = |name: &str| name.strip_prefix("Claude ").unwrap_or(name).to_owned();
    if let Some(name) = priced(model) {
        return short(name);
    }
    let Some(recorded) = recorded else {
        return model.to_owned();
    };
    let short = short(recorded);
    if priced(&model.replace('.', "-")).is_some() {
        format!("{short}{COPILOT_SUFFIX}")
    } else {
        short
    }
}

#[cfg(test)]
mod tests {
    use agent_dashboard_core::history::History;

    use super::{Names, model_name_from, short_names, worktree_name};

    fn priced(id: &str) -> Option<&'static str> {
        (id == "claude-opus-5-5").then_some("Claude Opus 5.5")
    }

    #[test]
    fn a_model_is_named_by_the_price_table_then_by_its_agent() {
        assert_eq!(model_name_from(priced, None, "claude-opus-5-5"), "Opus 5.5");
        assert_eq!(
            model_name_from(priced, Some("GPT-5.5"), "gpt-5.5"),
            "GPT-5.5"
        );
        assert_eq!(model_name_from(priced, None, "glm-4.6"), "glm-4.6");
    }

    #[test]
    fn copilots_id_for_a_claude_code_model_is_named_with_its_agent() {
        assert_eq!(
            model_name_from(priced, Some("Claude Opus 5.5"), "claude-opus-5.5"),
            "Opus 5.5, Copilot"
        );
        assert_eq!(
            model_name_from(priced, Some("Claude Opus 6"), "claude-opus-6"),
            "Opus 6"
        );
    }

    #[test]
    fn a_folder_under_a_small_drive_letter_is_the_project_itself_and_no_worktree() {
        let dir = tempfile::tempdir().unwrap();
        let mut history = History::open(&dir.path().join("history.sqlite")).unwrap();
        let [app, small, fix] = history
            .write(|w| {
                let app = w.project("C--code-app", Some(r"C:\code\app"))?;
                let small = w.project("c--code-app", Some(r"c:\code\app"))?;
                let fix = w.project("c--worktrees-fix", Some(r"c:\code\.worktrees\fix"))?;
                w.project("C--old-app", Some(r"C:\old\app"))?;
                w.project_checked(small, Some(app))?;
                w.project_checked(fix, Some(app))?;
                Ok([app, small, fix])
            })
            .unwrap();
        let names = Names::of(&history);
        assert_eq!(names.projects().count(), 2);
        assert_eq!(names.name(app), "code/app");
        assert_eq!(names.with_id("c--code-app"), Some(app));
        assert_eq!(names.transcript_folder(small), "c--code-app");
        assert_eq!(names.worktree(small), None);
        let worktree = names.worktree(fix).expect("it is a worktree");
        assert_eq!(worktree.name, "fix");
        assert_eq!(worktree.path, r"C:\code\.worktrees\fix");
    }

    #[test]
    fn a_worktree_is_named_by_its_folder_wherever_the_session_ran_in_it() {
        for (path, name) in [
            (r"C:\code\app\.worktrees\fix", "fix"),
            (r"C:\code\app\.worktrees\fix\apps\web", "fix"),
            ("/home/ada/app/.claude/worktrees/try-it", "try-it"),
            ("/home/ada/app-review", "app-review"),
        ] {
            assert_eq!(worktree_name(path), name);
        }
    }

    #[test]
    fn a_project_is_named_by_as_much_of_its_folder_as_tells_it_apart() {
        let names = short_names(&[
            Some(r"C:\code\agent-dashboard"),
            Some(r"C:\code\api\workspace"),
            Some(r"C:\bench\matrix\A-fathom-1\workspace"),
            Some(r"C:\bench\smoke\A-fathom-1\workspace\"),
            Some("/home/you/notes"),
            None,
        ]);
        assert_eq!(
            names,
            [
                Some("agent-dashboard".to_owned()),
                Some("api/workspace".to_owned()),
                Some("matrix/A-fathom-1/workspace".to_owned()),
                Some("smoke/A-fathom-1/workspace".to_owned()),
                Some("notes".to_owned()),
                None,
            ]
        );
    }

    #[test]
    fn the_same_folder_twice_is_named_as_it_is_once() {
        let names = short_names(&[
            Some(r"C:\code\app"),
            Some(r"C:\code\app"),
            Some(r"C:\old\app"),
        ]);
        assert_eq!(
            names,
            ["code/app", "code/app", "old/app"].map(|name| Some(name.to_owned()))
        );
    }
}
