//! Reading the history back, for reports and reconciliation.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::path::PathBuf;

use rusqlite::OptionalExtension;
use rusqlite::types::ValueRef;

use super::{History, HistoryError, ProjectKey, SessionKey};
use crate::agent::Agent;
use crate::limits::{LimitSnapshot, Source};
use crate::pricing::Charge;
use crate::tokens::Tokens;
use crate::usage_endpoint::{Outcome, State};

/// A request as the history holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredRequest<'a> {
    pub session: SessionKey,
    /// The project the request counts with: its repository's, for a session in a git worktree.
    pub project: ProjectKey,
    /// The project of the folder its session ran in; another than `project` for a session in a
    /// git worktree.
    pub folder: ProjectKey,
    /// The agent the request's session ran in.
    pub agent: Agent,
    /// The subagent that made the request; `None` for the session itself.
    pub subagent_id: Option<&'a str>,
    /// When the request was made, in milliseconds since the Unix epoch.
    pub timestamp_ms: i64,
    pub model: &'a str,
    pub tokens: Tokens,
    pub web_search_requests: u64,
    pub web_fetch_requests: u64,
    pub speed: Option<&'a str>,
    pub inference_geo: Option<&'a str>,
    pub skill: Option<&'a str>,
    pub mcp_server: Option<&'a str>,
    pub mcp_tool: Option<&'a str>,
    pub entrypoint: Option<&'a str>,
    pub agent_version: Option<&'a str>,
    /// Reasoning tokens, which the output tokens already count.
    pub reasoning_tokens: u64,
    /// Who started the request, where the agent says: `user`, `agent` or `sub-agent`.
    pub initiator: Option<&'a str>,
    /// What the request cost, as the agent recorded it; `None` where it records no charge.
    pub charge: Option<Charge>,
    /// Whether the request is one prompt and every model call it led to, as VS Code's chat
    /// session files record usage: its input and cache tokens are not recorded, and its charge
    /// is one total that is not split by kind of token.
    pub per_prompt: bool,
}

/// The agent of the session in a row of `sessions`: Copilot in VS Code for a session with a VS
/// Code harness, which the history stores under Copilot CLI's name (ADR 0017).
macro_rules! session_agent {
    () => {
        "CASE WHEN sessions.vscode_harness IS NOT NULL THEN 'copilot-vscode' ELSE sessions.agent END"
    };
}

/// A session as the history holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSession {
    pub key: SessionKey,
    pub session_id: String,
    /// The project the session counts with: its repository's, for a session in a git worktree.
    pub project: ProjectKey,
    /// The project of the folder the session ran in; another than `project` for a session in a
    /// git worktree.
    pub folder: ProjectKey,
    pub agent: Agent,
    /// The custom title, or else the AI title.
    pub title: Option<String>,
}

/// A project as the history holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredProject {
    pub key: ProjectKey,
    /// The folder in a data root's projects folder that holds the project's transcripts.
    pub transcript_folder: String,
    /// The working folder, once a transcript has named it.
    pub path: Option<String>,
    /// The project its sessions count with, when it stands for another's folder, as a git
    /// worktree's does for its repository's.
    pub counts_with: Option<ProjectKey>,
}

/// A message id the history holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldMessage {
    pub session: SessionKey,
    pub message_id: String,
    /// Whether a request id goes with it.
    pub with_request_id: bool,
}

/// A one-time import the history holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredImport {
    /// When the import last ran, in milliseconds since the Unix epoch.
    pub imported_ms: i64,
    /// Requests it added.
    pub requests: u64,
}

/// What Claude Code reports a session cost for one model, summed over its runs.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredReportedCost {
    pub session: SessionKey,
    pub model: String,
    pub cost_usd: f64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    /// Cache writes of both durations.
    pub cache_write: u64,
}

/// The columns [`each_request`] reads, in its order.
macro_rules! request_columns {
    () => {
        concat!(
            "requests.session, coalesce(projects.counts_with, projects.id), subagent_id, timestamp_ms, model, input_tokens,
             output_tokens, cache_read_tokens, cache_write_5m_tokens, cache_write_1h_tokens,
             web_search_requests, speed, inference_geo, skill, mcp_server, mcp_tool, entrypoint,
             claude_code_version, web_fetch_requests, ",
            session_agent!(),
            ", reasoning_tokens, initiator, charge_input_nano, charge_output_nano,
             charge_cache_read_nano, charge_cache_write_nano, requests.per_prompt, projects.id"
        )
    };
}

/// Calls `each` for every row of a query that selects [`request_columns`], until it breaks. A
/// request of an agent this version does not know is left out, since its tokens and cost may mean
/// something else.
fn each_request<B>(
    rows: &mut rusqlite::Rows<'_>,
    mut each: impl FnMut(&StoredRequest<'_>) -> ControlFlow<B>,
) -> Result<ControlFlow<B>, HistoryError> {
    while let Some(row) = rows.next()? {
        let text = |index: usize| -> Result<Option<&str>, HistoryError> {
            Ok(match row.get_ref(index)? {
                ValueRef::Text(text) => std::str::from_utf8(text).ok(),
                _ => None,
            })
        };
        let Some(agent) = text(19)?.and_then(Agent::from_name) else {
            continue;
        };
        let charge = match (
            row.get::<_, Option<u64>>(22)?,
            row.get::<_, Option<u64>>(23)?,
            row.get::<_, Option<u64>>(24)?,
            row.get::<_, Option<u64>>(25)?,
        ) {
            (None, None, None, None) => None,
            (input, output, cache_read, cache_write) => Some(Charge {
                input: input.unwrap_or(0),
                output: output.unwrap_or(0),
                cache_read: cache_read.unwrap_or(0),
                cache_write: cache_write.unwrap_or(0),
            }),
        };
        let flow = each(&StoredRequest {
            session: SessionKey(row.get(0)?),
            project: ProjectKey(row.get(1)?),
            folder: ProjectKey(row.get(27)?),
            agent,
            subagent_id: text(2)?,
            timestamp_ms: row.get(3)?,
            model: text(4)?.unwrap_or_default(),
            tokens: Tokens {
                input: row.get(5)?,
                output: row.get(6)?,
                cache_read: row.get(7)?,
                cache_write_5m: row.get(8)?,
                cache_write_1h: row.get(9)?,
            },
            web_search_requests: row.get(10)?,
            web_fetch_requests: row.get(18)?,
            speed: text(11)?,
            inference_geo: text(12)?,
            skill: text(13)?,
            mcp_server: text(14)?,
            mcp_tool: text(15)?,
            entrypoint: text(16)?,
            agent_version: text(17)?,
            reasoning_tokens: row.get(20)?,
            initiator: text(21)?,
            charge,
            per_prompt: row.get(26)?,
        });
        if flow.is_break() {
            return Ok(flow);
        }
    }
    Ok(ControlFlow::Continue(()))
}

/// `each` for a reader that always goes on.
fn to_the_end(
    mut each: impl FnMut(&StoredRequest<'_>),
) -> impl FnMut(&StoredRequest<'_>) -> ControlFlow<()> {
    move |request| {
        each(request);
        ControlFlow::Continue(())
    }
}

/// The columns [`stored_session`] reads, in its order.
macro_rules! session_columns {
    () => {
        concat!(
            "sessions.id, session_id, coalesce(projects.counts_with, projects.id),
             coalesce(custom_title, ai_title), ",
            session_agent!(),
            ", projects.id"
        )
    };
}

/// A session from a row of [`session_columns`]; `None` for a session of an agent this version
/// does not know, which is left out as its requests are.
fn stored_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<StoredSession>> {
    let Some(agent) = Agent::from_name(&row.get::<_, String>(4)?) else {
        return Ok(None);
    };
    Ok(Some(StoredSession {
        key: SessionKey(row.get(0)?),
        session_id: row.get(1)?,
        project: ProjectKey(row.get(2)?),
        folder: ProjectKey(row.get(5)?),
        title: row.get(3)?,
        agent,
    }))
}

/// A reported cost from a row of its session, model, cost and the four token sums.
fn stored_reported_cost(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredReportedCost> {
    Ok(StoredReportedCost {
        session: SessionKey(row.get(0)?),
        model: row.get(1)?,
        cost_usd: row.get(2)?,
        input: row.get(3)?,
        output: row.get(4)?,
        cache_read: row.get(5)?,
        cache_write: row.get(6)?,
    })
}

impl History {
    /// Calls `each` for every request made from `from_ms` up to, but not including, `to_ms`,
    /// oldest first.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn for_each_request(
        &self,
        from_ms: i64,
        to_ms: i64,
        each: impl FnMut(&StoredRequest<'_>),
    ) -> Result<(), HistoryError> {
        self.try_for_each_request(from_ms, to_ms, to_the_end(each))
            .map(drop)
    }

    /// Calls `each` for every request made from `from_ms` up to, but not including, `to_ms`,
    /// oldest first, until it breaks.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn try_for_each_request<B>(
        &self,
        from_ms: i64,
        to_ms: i64,
        each: impl FnMut(&StoredRequest<'_>) -> ControlFlow<B>,
    ) -> Result<ControlFlow<B>, HistoryError> {
        let mut statement = self.conn.prepare_cached(concat!(
            "SELECT ",
            request_columns!(),
            " FROM requests JOIN sessions ON sessions.id = requests.session
             JOIN projects ON projects.id = sessions.project
             WHERE timestamp_ms >= ?1 AND timestamp_ms < ?2
             ORDER BY timestamp_ms"
        ))?;
        each_request(&mut statement.query([from_ms, to_ms])?, each)
    }

    /// How many requests were made from `from_ms` up to, but not including, `to_ms`.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn count_requests(&self, from_ms: i64, to_ms: i64) -> Result<u64, HistoryError> {
        Ok(self
            .conn
            .prepare_cached(
                "SELECT count(*) FROM requests WHERE timestamp_ms >= ?1 AND timestamp_ms < ?2",
            )?
            .query_row([from_ms, to_ms], |row| row.get(0))?)
    }

    /// Calls `each` for every request of one session, its subagents' included, oldest first.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn for_each_request_in_session(
        &self,
        session: SessionKey,
        each: impl FnMut(&StoredRequest<'_>),
    ) -> Result<(), HistoryError> {
        self.try_for_each_request_in_session(session, to_the_end(each))
            .map(drop)
    }

    /// Calls `each` for every request of one session, its subagents' included, oldest first,
    /// until it breaks.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn try_for_each_request_in_session<B>(
        &self,
        session: SessionKey,
        each: impl FnMut(&StoredRequest<'_>) -> ControlFlow<B>,
    ) -> Result<ControlFlow<B>, HistoryError> {
        let mut statement = self.conn.prepare_cached(concat!(
            "SELECT ",
            request_columns!(),
            " FROM requests JOIN sessions ON sessions.id = requests.session
             JOIN projects ON projects.id = sessions.project
             WHERE requests.session = ?1
             ORDER BY timestamp_ms"
        ))?;
        each_request(&mut statement.query([session.0])?, each)
    }

    /// A number that changes whenever another connection, in this process or another, commits a
    /// change to the history (SQLite's `data_version`).
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn data_version(&self) -> Result<i64, HistoryError> {
        Ok(self
            .conn
            .pragma_query_value(None, "data_version", |row| row.get(0))?)
    }

    /// How many requests were made from `since_ms` on, their output tokens, and the time of the
    /// latest: together they change when requests arrive or a streamed one is completed.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn recent_requests(&self, since_ms: i64) -> Result<(u64, u64, Option<i64>), HistoryError> {
        Ok(self
            .conn
            .prepare_cached(
                "SELECT count(*), coalesce(sum(output_tokens), 0), max(timestamp_ms)
                 FROM requests WHERE timestamp_ms >= ?1",
            )?
            .query_row([since_ms], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })?)
    }

    /// When the history's first request was made.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn first_request_ms(&self) -> Result<Option<i64>, HistoryError> {
        Ok(self
            .conn
            .prepare_cached("SELECT min(timestamp_ms) FROM requests")?
            .query_row([], |row| row.get(0))?)
    }

    /// When the newest plan-limit reading was taken, from any source.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn latest_limit_ms(&self) -> Result<Option<i64>, HistoryError> {
        Ok(self
            .conn
            .prepare_cached("SELECT max(observed_ms) FROM limit_snapshots")?
            .query_row([], |row| row.get(0))?)
    }

    /// Every reading of one plan window from `from_ms` up to, but not including, `to_ms`, from
    /// any source, oldest first.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn limit_snapshots(
        &self,
        window: &str,
        from_ms: i64,
        to_ms: i64,
    ) -> Result<Vec<LimitSnapshot>, HistoryError> {
        let mut statement = self.conn.prepare_cached(
            "SELECT source, observed_ms, used_percentage, resets_at_ms, used, entitlement
             FROM limit_snapshots
             WHERE window = ?1 AND observed_ms >= ?2 AND observed_ms < ?3
             ORDER BY observed_ms",
        )?;
        let mut rows = statement.query(rusqlite::params![window, from_ms, to_ms])?;
        let mut snapshots = Vec::new();
        while let Some(row) = rows.next()? {
            if let Some(source) = Source::from_name(&row.get::<_, String>(0)?) {
                snapshots.push(LimitSnapshot {
                    window: window.to_owned(),
                    source,
                    observed_ms: row.get(1)?,
                    used_percentage: row.get(2)?,
                    resets_at_ms: row.get(3)?,
                    used: row.get(4)?,
                    entitlement: row.get(5)?,
                });
            }
        }
        Ok(snapshots)
    }

    /// Every session the history holds.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn sessions(&self) -> Result<Vec<StoredSession>, HistoryError> {
        let mut statement = self.conn.prepare_cached(concat!(
            "SELECT ",
            session_columns!(),
            " FROM sessions JOIN projects ON projects.id = sessions.project"
        ))?;
        let sessions = statement
            .query_map([], stored_session)?
            .filter_map(Result::transpose)
            .collect::<Result<_, _>>()?;
        Ok(sessions)
    }

    /// The session with the agent's `session_id`, when the history holds it.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn session(&self, session_id: &str) -> Result<Option<StoredSession>, HistoryError> {
        let mut statement = self.conn.prepare_cached(concat!(
            "SELECT ",
            session_columns!(),
            " FROM sessions JOIN projects ON projects.id = sessions.project
             WHERE session_id = ?1"
        ))?;
        Ok(statement
            .query_row([session_id], stored_session)
            .optional()?
            .flatten())
    }

    /// Every project the history holds, those that count with another included.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn projects(&self) -> Result<Vec<StoredProject>, HistoryError> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT id, transcript_folder, path, counts_with FROM projects")?;
        let projects = statement
            .query_map([], |row| {
                Ok(StoredProject {
                    key: ProjectKey(row.get(0)?),
                    transcript_folder: row.get(1)?,
                    path: row.get(2)?,
                    counts_with: row.get::<_, Option<i64>>(3)?.map(ProjectKey),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(projects)
    }

    /// How many projects the history holds, and how many of them count with another: together they
    /// change when requests come to count with another project.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn project_counts(&self) -> Result<(u64, u64), HistoryError> {
        Ok(self
            .conn
            .prepare_cached("SELECT count(*), count(counts_with) FROM projects")?
            .query_row([], |row| Ok((row.get(0)?, row.get(1)?)))?)
    }

    /// The projects whose working folder has not been looked at for the project it counts with,
    /// each with the folder that holds its transcripts and that working folder.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn unchecked_projects(&self) -> Result<Vec<(ProjectKey, String, String)>, HistoryError> {
        Ok(self
            .conn
            .prepare_cached(
                "SELECT id, transcript_folder, path FROM projects
                 WHERE folder_checked = 0 AND path IS NOT NULL ORDER BY id",
            )?
            .query_map([], |row| {
                Ok((ProjectKey(row.get(0)?), row.get(1)?, row.get(2)?))
            })?
            .collect::<Result<_, _>>()?)
    }

    /// The kind of agent each of a session's subagents is, by subagent id, as far as the history
    /// knows it.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn subagent_types(
        &self,
        session: SessionKey,
    ) -> Result<HashMap<String, String>, HistoryError> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT subagent_id, agent_type FROM subagents WHERE session = ?1")?;
        let types = statement
            .query_map([session.0], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(types)
    }

    /// The kind of agent every subagent is, by session and subagent id, as far as the history
    /// knows it.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn all_subagent_types(
        &self,
    ) -> Result<HashMap<(SessionKey, String), String>, HistoryError> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT session, subagent_id, agent_type FROM subagents")?;
        let types = statement
            .query_map([], |row| {
                Ok(((SessionKey(row.get(0)?), row.get(1)?), row.get(2)?))
            })?
            .collect::<Result<_, _>>()?;
        Ok(types)
    }

    /// Every model the history's requests name, in order.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn models(&self) -> Result<Vec<String>, HistoryError> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT DISTINCT model FROM requests ORDER BY model")?;
        let models = statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(models)
    }

    /// The cost Claude Code reports for each session and model, summed over its runs.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn reported_costs(&self) -> Result<Vec<StoredReportedCost>, HistoryError> {
        let mut statement = self.conn.prepare_cached(
            "SELECT session, model, sum(cost_usd), sum(input_tokens), sum(output_tokens),
                 sum(cache_read_tokens), sum(cache_write_tokens)
             FROM reported_costs
             GROUP BY session, model",
        )?;
        let costs = statement
            .query_map([], stored_reported_cost)?
            .collect::<Result<_, _>>()?;
        Ok(costs)
    }

    /// The cost Claude Code reports for each model of one session, summed over its runs.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn session_reported_costs(
        &self,
        session: SessionKey,
    ) -> Result<Vec<StoredReportedCost>, HistoryError> {
        let mut statement = self.conn.prepare_cached(
            "SELECT session, model, sum(cost_usd), sum(input_tokens), sum(output_tokens),
                 sum(cache_read_tokens), sum(cache_write_tokens)
             FROM reported_costs
             WHERE session = ?1
             GROUP BY session, model",
        )?;
        let costs = statement
            .query_map([session.0], stored_reported_cost)?
            .collect::<Result<_, _>>()?;
        Ok(costs)
    }

    /// Every message id the history holds.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn message_ids(&self) -> Result<Vec<HeldMessage>, HistoryError> {
        let mut statement = self.conn.prepare(
            "SELECT session, message_id, request_id IS NOT NULL FROM requests
             WHERE message_id IS NOT NULL",
        )?;
        let held = statement
            .query_map([], |row| {
                Ok(HeldMessage {
                    session: SessionKey(row.get(0)?),
                    message_id: row.get(1)?,
                    with_request_id: row.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(held)
    }

    /// The latest reading of each plan window, from any source.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn latest_limits(&self) -> Result<Vec<LimitSnapshot>, HistoryError> {
        let mut statement = self.conn.prepare_cached(
            "SELECT window, source, observed_ms, used_percentage, resets_at_ms, used, entitlement
             FROM limit_snapshots AS reading
             WHERE observed_ms = (
                 SELECT max(observed_ms) FROM limit_snapshots WHERE window = reading.window
             )
             ORDER BY window, source",
        )?;
        let mut seen = std::collections::HashSet::new();
        let mut snapshots = Vec::new();
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let window: String = row.get(0)?;
            let Some(source) = Source::from_name(&row.get::<_, String>(1)?) else {
                continue;
            };
            if seen.insert(window.clone()) {
                snapshots.push(LimitSnapshot {
                    window,
                    source,
                    observed_ms: row.get(2)?,
                    used_percentage: row.get(3)?,
                    resets_at_ms: row.get(4)?,
                    used: row.get(5)?,
                    entitlement: row.get(6)?,
                });
            }
        }
        Ok(snapshots)
    }

    /// Whether the usage endpoint is on, and how asking it last went.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn usage_endpoint(&self) -> Result<State, HistoryError> {
        let state = self
            .conn
            .prepare_cached(
                "SELECT enabled, next_ask_ms, rate_limited, asked_ms, outcome, detail
                 FROM usage_endpoint WHERE id = 1",
            )?
            .query_row([], |row| {
                Ok(State {
                    enabled: row.get(0)?,
                    next_ask_ms: row.get(1)?,
                    rate_limited: row.get(2)?,
                    asked_ms: row.get(3)?,
                    outcome: row
                        .get::<_, Option<String>>(4)?
                        .and_then(|name| Outcome::from_name(&name)),
                    detail: row.get(5)?,
                })
            })
            .optional()?;
        Ok(state.unwrap_or_default())
    }

    /// The history's schema version.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn schema_version(&self) -> Result<u32, HistoryError> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))?)
    }

    /// The settings every surface shares, by name.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn settings(&self) -> Result<HashMap<String, String>, HistoryError> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT name, value FROM settings")?;
        let settings = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(settings)
    }

    /// The data folders the person added, each with the agent whose data it holds, in the order
    /// they were added; a folder of an agent this version does not know is left out.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn data_folders(&self) -> Result<Vec<(PathBuf, Agent)>, HistoryError> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT path, agent FROM data_folders ORDER BY added_ms, path")?;
        let folders = statement
            .query_map([], |row| {
                let path = PathBuf::from(row.get::<_, String>(0)?);
                Ok(Agent::from_name(&row.get::<_, String>(1)?).map(|agent| (path, agent)))
            })?
            .filter_map(Result::transpose)
            .collect::<Result<_, _>>()?;
        Ok(folders)
    }

    /// The agents whose sessions the history holds.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn agents(&self) -> Result<Vec<Agent>, HistoryError> {
        let mut statement = self.conn.prepare_cached(concat!(
            "SELECT DISTINCT ",
            session_agent!(),
            " FROM sessions"
        ))?;
        let mut agents: Vec<Agent> = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .filter_map(|name| name.ok().and_then(|name| Agent::from_name(&name)))
            .collect();
        agents.sort();
        Ok(agents)
    }

    /// The names the agents show for their models, by agent and model id.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn model_names(&self) -> Result<HashMap<(Agent, String), String>, HistoryError> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT agent, model, name FROM model_names")?;
        let mut names = HashMap::new();
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            if let Some(agent) = Agent::from_name(&row.get::<_, String>(0)?) {
                names.insert((agent, row.get(1)?), row.get(2)?);
            }
        }
        Ok(names)
    }

    /// The import from `source`, if the history holds one.
    ///
    /// # Errors
    ///
    /// SQLite errors.
    pub fn import(&self, source: &str) -> Result<Option<StoredImport>, HistoryError> {
        let import = self
            .conn
            .prepare_cached("SELECT imported_ms, requests FROM imports WHERE source = ?1")?
            .query_row([source], |row| {
                Ok(StoredImport {
                    imported_ms: row.get(0)?,
                    requests: row.get(1)?,
                })
            })
            .optional()?;
        Ok(import)
    }
}
