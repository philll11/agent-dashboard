//! Answers to the dashboard's requests, from the history and the core's queries.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use agent_dashboard_core::agent::Agent;
use agent_dashboard_core::history::{self, History, HistoryError, ProjectKey};
use agent_dashboard_core::import;
use agent_dashboard_core::limits::{self, LimitSnapshot, Source};
use agent_dashboard_core::price_refresh;
use agent_dashboard_core::pricing::{self, PriceTable};
use agent_dashboard_core::reconcile;
use agent_dashboard_core::report::{self, Filter, Range};
use agent_dashboard_core::roots::{self, RootSource, RootStatus};
use agent_dashboard_core::tokens;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::app::{self, App};
use crate::names::{Names, model_name};
use crate::protocol::{
    Access, AgentChoice, Choices, Cost, CostPoint, CostProvenance, Credit, Day, DayCost, Days,
    EndpointParams, FastPrices, Folder, FolderParams, FolderState, Health, HistoryFacts,
    ImportDone, ImportOffer, Imported, Initiators, Level, LongPrompt, Model, ModelDay, ModelRow,
    Overview, OverviewParams, PriceDrift, PriceRefresh, PriceRow, Prices, PricesParams, Project,
    ProjectRow, Provenance, SessionDetail, SessionFigure, SessionOrder, SessionParams, SessionRow,
    SessionsPage, SessionsParams, Settings, SettingsChange, Status, StatusLineApply,
    StatusLineParams, StatusLinePlan, Tokens, Totals, WhoRow, WindowReading, Worktree,
};
use crate::search::Search;
use crate::statusline;
use crate::workers::Triggers;
use crate::{Shared, lock};

/// The most sessions one page holds.
const LONGEST_PAGE: u32 = 500;

/// Why a request could not be answered, with its JSON-RPC error code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fault {
    pub code: i32,
    pub message: String,
}

impl Fault {
    /// JSON-RPC's code for a method the server does not have.
    pub const METHOD_NOT_FOUND: i32 = -32601;
    /// JSON-RPC's code for parameters that do not fit the method.
    pub const INVALID_PARAMS: i32 = -32602;
    /// JSON-RPC's code for a failure inside the server.
    pub const INTERNAL_ERROR: i32 = -32603;
    /// The Language Server Protocol's code for a request that was cancelled, which JSON-RPC
    /// leaves to the application.
    pub const REQUEST_CANCELLED: i32 = -32800;
    /// The code for a history that a newer agent-dashboard upgraded beyond what this one reads,
    /// which a dashboard shows as a state of its own; JSON-RPC leaves -32000 to -32099 to servers.
    pub const HISTORY_TOO_NEW: i32 = -32001;

    fn invalid(message: impl Into<String>) -> Self {
        Self {
            code: Self::INVALID_PARAMS,
            message: message.into(),
        }
    }

    fn internal(message: impl Into<String>) -> Self {
        Self {
            code: Self::INTERNAL_ERROR,
            message: message.into(),
        }
    }
}

impl From<HistoryError> for Fault {
    fn from(error: HistoryError) -> Self {
        let code = if matches!(error, HistoryError::TooNew { .. }) {
            Self::HISTORY_TOO_NEW
        } else {
            Self::INTERNAL_ERROR
        };
        Self {
            code,
            message: error.to_string(),
        }
    }
}

pub struct Answers {
    app: App,
    shared: Arc<Mutex<Shared>>,
    triggers: Triggers,
    history: Option<History>,
}

impl Answers {
    pub fn new(app: App, shared: Arc<Mutex<Shared>>, triggers: Triggers) -> Self {
        Self {
            app,
            shared,
            triggers,
            history: None,
        }
    }

    pub fn answer(&mut self, method: &str, params: Value) -> Result<Value, Fault> {
        let app = self.shared_app().at(app::now());
        match method {
            "status" => self.status(&app).and_then(json),
            "overview" => parse(params)
                .and_then(|p| self.overview(&app, &p))
                .and_then(json),
            "sessions" => parse(params)
                .and_then(|p| self.sessions(&app, &p))
                .and_then(json),
            "session" => parse(params)
                .and_then(|p| self.session(&app, &p))
                .and_then(json),
            "choices" => self.choices(&app).and_then(json),
            "limits" => self.limits(&app).and_then(json),
            "prices" => parse(params)
                .and_then(|p| self.prices(&app, &p))
                .and_then(json),
            "health" => json(self.health(&app)),
            "refresh" => {
                let _ = self.triggers.read.send(());
                Ok(Value::Null)
            }
            "endpoint/set" => parse(params)
                .and_then(|p| self.set_endpoint(&p))
                .and_then(json),
            "statusLine/plan" => parse(params)
                .map(|p| plan_status_line(&app, &p))
                .and_then(json),
            "statusLine/apply" => parse(params)
                .and_then(|p| apply_status_line(&app, &p))
                .map(|replaced_predecessor| {
                    if replaced_predecessor {
                        self.bring_in_predecessor_limits();
                    }
                    Value::Null
                })
                .and_then(json),
            "settings" => self.settings(&app).and_then(json),
            "settings/set" => parse(params)
                .and_then(|p| self.set_settings(&p))
                .and_then(json),
            "folders/add" => parse(params)
                .and_then(|p| self.add_folder(&app, &p))
                .and_then(json),
            "folders/remove" => parse(params)
                .and_then(|p| self.remove_folder(&p))
                .and_then(json),
            "import/offer" => self.import_offer(&app).and_then(json),
            "import/run" => self.run_import(&app).and_then(json),
            "import/dismiss" => self.dismiss_import().and_then(json),
            "export/name" => parse(params)
                .and_then(|p| crate::export::name(&app, &p).map_err(Fault::internal))
                .and_then(|name| json(crate::protocol::ExportName { name })),
            other => Err(Fault {
                code: Fault::METHOD_NOT_FOUND,
                message: format!("agent-dashboard has no method {other}"),
            }),
        }
    }

    fn history(&mut self) -> Result<&History, Fault> {
        if self.history.is_none() {
            match self.app.open_history() {
                Ok(history) => self.history = Some(history),
                Err(message) => {
                    let code = if self.too_new().is_some() {
                        Fault::HISTORY_TOO_NEW
                    } else {
                        Fault::INTERNAL_ERROR
                    };
                    return Err(Fault { code, message });
                }
            }
        }
        Ok(self.history.as_ref().expect("opened above"))
    }

    /// The app with the settings every surface shares, as the history holds them now.
    fn shared_app(&mut self) -> App {
        if self.history.is_none() {
            self.history = self.app.open_history().ok();
        }
        match &self.history {
            Some(history) => self.app.with_shared(history),
            None => self.app.clone(),
        }
    }

    /// The schema of the newer agent-dashboard that upgraded the history, when that is why it
    /// cannot be opened.
    fn too_new(&self) -> Option<u32> {
        match History::open(self.app.history_path.as_ref()?) {
            Err(HistoryError::TooNew { schema }) => Some(schema),
            _ => None,
        }
    }

    /// Brings in the plan limits claude-dashboard's status line recorded since the history was
    /// adopted from it. The status line already runs agent-dashboard by then, so a failure leaves
    /// a gap in the readings rather than undoing the change.
    fn bring_in_predecessor_limits(&mut self) {
        let Some(predecessor) = history::predecessor_path() else {
            return;
        };
        if let Ok(history) = self.history_mut() {
            let _ = history.bring_in_limits(&predecessor);
        }
    }

    fn history_mut(&mut self) -> Result<&mut History, Fault> {
        self.history()?;
        Ok(self.history.as_mut().expect("opened above"))
    }

    fn status(&mut self, app: &App) -> Result<Status, Fault> {
        let history = self.history()?;
        let today = app.now_zoned().date();
        let week_start = app.start_of_week(today);
        let totals_of = |first: Date| {
            report::totals(
                history,
                &app.prices,
                Range::days(first, today, &app.zone),
                &Filter::default(),
            )
        };
        let today_totals = totals(&totals_of(today)?);
        let week_totals = totals(&totals_of(week_start)?);
        let first_day = history
            .first_request_ms()?
            .and_then(|ms| Timestamp::from_millisecond(ms).ok())
            .map(|at| at.to_zoned_datetime(app.zone.clone()).date().to_string());
        let limits = history
            .latest_limits()?
            .iter()
            .map(|reading| window_reading(app, reading))
            .collect();
        let access = access(history);
        let shared = lock(&self.shared);
        Ok(Status {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            time_zone: app.zone.iana_name().unwrap_or("UTC").to_owned(),
            today: today.to_string(),
            first_day,
            read_ms: shared.read_ms,
            reading: shared
                .reading
                .filter(|progress| progress.done < progress.total),
            access,
            limits,
            today_totals,
            week_totals,
            week_start: week_start_name(app).to_owned(),
        })
    }

    fn overview(&mut self, app: &App, params: &OverviewParams) -> Result<Overview, Fault> {
        let range = range(app, &params.days)?;
        let history = self.history()?;
        let names = Names::of(history);
        let filter = filter(&names, &params.filters)?;
        let summary = report::summary(history, &app.prices, range, &filter, &app.zone)?;
        Ok(Overview {
            days: params.days.clone(),
            totals: totals(&summary.totals),
            by_day: summary
                .days
                .iter()
                .map(|day| Day {
                    date: day.day.to_string(),
                    totals: totals(&day.totals),
                    models: day
                        .models
                        .iter()
                        .map(|model| ModelDay {
                            model: model.model.clone(),
                            totals: totals(&model.totals),
                        })
                        .collect(),
                })
                .collect(),
            models: summary
                .models
                .iter()
                .map(|model| ModelRow {
                    model: model_of(app, &model.model),
                    totals: totals(&model.totals),
                })
                .collect(),
            projects: summary
                .projects
                .iter()
                .map(|project| ProjectRow {
                    project: names.project(project.totals.project),
                    worktrees: worktrees(&names, &project.totals.worktrees),
                    sessions: project.totals.sessions,
                    last_ms: project.totals.last_ms,
                    totals: totals(&project.totals.totals),
                    daily_cost: project
                        .daily_cost
                        .iter()
                        .map(|(day, usd)| DayCost {
                            date: day.to_string(),
                            usd: *usd,
                        })
                        .collect(),
                })
                .collect(),
        })
    }

    fn sessions(&mut self, app: &App, params: &SessionsParams) -> Result<SessionsPage, Fault> {
        let range = range(app, &params.days)?;
        let history = self.history()?;
        let matching = matching_sessions(
            app,
            history,
            range,
            &params.filters,
            params.search.as_deref(),
            params.order.unwrap_or_default(),
        )?;
        let limit = params.limit.clamp(1, LONGEST_PAGE) as usize;
        Ok(SessionsPage {
            total: matching.len() as u64,
            totals: totals(&added(&matching)),
            rows: matching
                .into_iter()
                .skip(params.offset as usize)
                .take(limit)
                .map(|session| session.row)
                .collect(),
        })
    }

    fn session(&mut self, app: &App, params: &SessionParams) -> Result<SessionDetail, Fault> {
        let history = self.history()?;
        let stored = history
            .session(&params.id)?
            .ok_or_else(|| Fault::invalid(format!("The history holds no session {}", params.id)))?;
        let detail = report::session_detail(history, &app.prices, stored.key)?
            .ok_or_else(|| Fault::invalid(format!("Session {} has no requests", params.id)))?;
        let names = Names::of(history);
        let reported = reconcile::reported_for(history, stored.key)?;
        let (reported_usd, drift) = own_figure(
            Some(&reported).filter(|reported| !reported.is_empty()),
            &detail.models,
        );
        let agent_types = history.subagent_types(stored.key)?;
        let mut who: Vec<WhoRow> = detail
            .own_models
            .iter()
            .map(|model| WhoRow {
                subagent: None,
                agent_type: None,
                model: model_of(app, &model.model),
                first_ms: detail.first_ms,
                last_ms: detail.last_ms,
                totals: totals(&model.totals),
            })
            .collect();
        for subagent in &detail.subagents {
            who.extend(subagent.models.iter().map(|model| WhoRow {
                subagent: Some(subagent.subagent_id.clone()),
                agent_type: agent_types.get(&subagent.subagent_id).cloned(),
                model: model_of(app, &model.model),
                first_ms: subagent.first_ms,
                last_ms: subagent.last_ms,
                totals: totals(&model.totals),
            }));
        }
        let project = names.project(stored.project);
        let folder = names.transcript_folder(stored.folder);
        let transcript = app
            .roots
            .iter()
            .map(|root| {
                root.path
                    .join("projects")
                    .join(folder)
                    .join(format!("{}.jsonl", stored.session_id))
            })
            .find(|path| path.is_file())
            .map(|path| path.display().to_string());
        let credits = |credits: &[report::Credit]| -> Vec<Credit> {
            credits
                .iter()
                .map(|credit| Credit {
                    name: credit.name.clone(),
                    tool: credit.tool.clone(),
                    totals: totals(&credit.totals),
                })
                .collect()
        };
        Ok(SessionDetail {
            id: stored.session_id,
            title: stored.title,
            project,
            worktree: names.worktree(stored.folder).cloned(),
            transcript,
            first_ms: detail.first_ms,
            last_ms: detail.last_ms,
            agent_version: detail.agent_version.clone(),
            agent: stored.agent.as_str().to_owned(),
            initiators: (!detail.by_initiator.is_empty()).then(|| {
                let count = |name: &str| detail.by_initiator.get(name).copied().unwrap_or(0);
                Initiators {
                    you: count("user"),
                    agent: count("agent"),
                    sub_agents: count("sub-agent"),
                }
            }),
            entrypoint: detail.entrypoint.clone(),
            totals: totals(&detail.totals),
            own: totals(&detail.own),
            reported_usd,
            drift,
            cumulative_cost: detail
                .cumulative_cost
                .iter()
                .map(|&(ms, usd)| CostPoint { ms, usd })
                .collect(),
            who,
            skills: credits(&detail.skills),
            mcp_tools: credits(&detail.mcp_tools),
            uncredited: totals(&detail.uncredited),
        })
    }

    fn limits(&mut self, app: &App) -> Result<crate::protocol::Limits, Fault> {
        Ok(crate::limits::view(app, self.history()?)?)
    }

    /// Turns the usage endpoint on or off; once on, it is asked as soon as its rules allow.
    fn set_endpoint(&mut self, params: &EndpointParams) -> Result<Value, Fault> {
        let history = self.history_mut()?;
        history
            .write(|w| w.set_usage_endpoint(params.enabled))
            .map_err(Fault::from)?;
        if params.enabled {
            let _ = self.triggers.endpoint.send(());
        }
        Ok(Value::Null)
    }

    fn settings(&mut self, app: &App) -> Result<Settings, Fault> {
        let shared = self.history()?.settings()?;
        let chosen = app.zone.iana_name().unwrap_or("UTC");
        let system = app.system_zone.iana_name().unwrap_or("UTC");
        Ok(Settings {
            time_zone: (app.zone != app.system_zone).then(|| chosen.to_owned()),
            system_time_zone: system.to_owned(),
            week_start: week_start_name(app).to_owned(),
            tray: app::shows_tray(&shared),
            keep_running: app::keeps_running(&shared),
        })
    }

    fn set_settings(&mut self, change: &SettingsChange) -> Result<Value, Fault> {
        let zone = match change.time_zone.as_deref() {
            None => None,
            Some("") => Some(None),
            Some(name) => {
                let zone = TimeZone::get(name)
                    .map_err(|_| Fault::invalid(format!("{name} is not a time zone")))?;
                Some(Some(zone.iana_name().unwrap_or(name).to_owned()))
            }
        };
        let week_start = match change.week_start.as_deref() {
            None => None,
            Some(name) => Some(
                app::weekday(name)
                    .ok_or_else(|| Fault::invalid(format!("{name} is not a day of the week")))?,
            ),
        };
        self.history_mut()?
            .write(|w| {
                if let Some(zone) = &zone {
                    w.set_setting(app::TIME_ZONE_SETTING, zone.as_deref())?;
                }
                if let Some(day) = week_start {
                    let name = app::WEEKDAYS
                        .iter()
                        .find(|(_, weekday)| *weekday == day)
                        .map(|(name, _)| *name);
                    w.set_setting(app::WEEK_START_SETTING, name)?;
                }
                if let Some(on) = change.tray {
                    w.set_setting(app::TRAY_SETTING, Some(if on { "on" } else { "off" }))?;
                }
                if let Some(on) = change.keep_running {
                    w.set_setting(
                        app::KEEP_RUNNING_SETTING,
                        Some(if on { "on" } else { "off" }),
                    )?;
                }
                Ok(())
            })
            .map_err(Fault::from)?;
        if let Some(on) = change.price_refresh {
            price_refresh::switch(self.history_mut()?, on).map_err(Fault::from)?;
            if on {
                let _ = self.triggers.prices.send(());
            }
        }
        Ok(Value::Null)
    }

    fn add_folder(&mut self, app: &App, params: &FolderParams) -> Result<Value, Fault> {
        let path = std::path::Path::new(params.path.trim());
        if !path.is_absolute() {
            return Err(Fault::invalid(format!(
                "{} is not a full path to a folder",
                path.display()
            )));
        }
        let now_ms = app.now.as_millisecond();
        let path = path.display().to_string();
        let agent = agent_named(params.agent.as_deref())?.unwrap_or(Agent::ClaudeCode);
        self.history_mut()?
            .write(|w| w.add_data_folder(&path, agent, now_ms))
            .map_err(Fault::from)?;
        let _ = self.triggers.read.send(());
        Ok(Value::Null)
    }

    fn remove_folder(&mut self, params: &FolderParams) -> Result<Value, Fault> {
        self.history_mut()?
            .write(|w| w.remove_data_folder(&params.path))
            .map_err(Fault::from)?;
        Ok(Value::Null)
    }

    /// What the claude-usage dashboard's database in a data folder would add, if there is one.
    fn import_offer(&mut self, app: &App) -> Result<Option<ImportOffer>, Fault> {
        let Some(database) = app
            .roots
            .iter()
            .find_map(|root| import::claude_usage_database(&root.path))
        else {
            return Ok(None);
        };
        let history = self.history()?;
        let preview = import::preview_claude_usage(history, &database)
            .map_err(|error| Fault::internal(error.to_string()))?;
        let day = |ms: i64| {
            Timestamp::from_millisecond(ms)
                .ok()
                .map(|at| at.to_zoned_datetime(app.zone.clone()).date().to_string())
        };
        let dismissed = history
            .settings()?
            .get(IMPORT_DISMISSED_SETTING)
            .is_some_and(|source| source == import::CLAUDE_USAGE);
        Ok(Some(ImportOffer {
            path: database.display().to_string(),
            requests: preview.requests,
            first_day: preview.span_ms.and_then(|(first, _)| day(first)),
            last_day: preview.span_ms.and_then(|(_, last)| day(last)),
            dismissed,
        }))
    }

    fn run_import(&mut self, app: &App) -> Result<ImportDone, Fault> {
        let database = app
            .roots
            .iter()
            .find_map(|root| import::claude_usage_database(&root.path))
            .ok_or_else(|| Fault::invalid("There is no claude-usage database to import."))?;
        let now_ms = app.now.as_millisecond();
        let report = import::import_claude_usage(self.history_mut()?, &database, now_ms)
            .map_err(|error| Fault::internal(error.to_string()))?;
        Ok(ImportDone {
            imported: report.imported,
            already_held: report.already_held,
            unreadable: report.unreadable,
        })
    }

    fn dismiss_import(&mut self) -> Result<Value, Fault> {
        self.history_mut()?
            .write(|w| w.set_setting(IMPORT_DISMISSED_SETTING, Some(import::CLAUDE_USAGE)))
            .map_err(Fault::from)?;
        Ok(Value::Null)
    }

    fn choices(&mut self, app: &App) -> Result<Choices, Fault> {
        let history = self.history()?;
        let names = Names::of(history);
        let mut projects: Vec<Project> = names.projects().cloned().collect();
        projects.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        let mut models: Vec<Model> = history
            .models()?
            .iter()
            .map(|model| model_of(app, model))
            .collect();
        models.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        let agents = history
            .agents()?
            .into_iter()
            .map(|agent| AgentChoice {
                id: agent.as_str().to_owned(),
                name: agent.display_name().to_owned(),
            })
            .collect();
        Ok(Choices {
            agents,
            projects,
            models,
        })
    }

    fn prices(&mut self, app: &App, params: &PricesParams) -> Result<Prices, Fault> {
        let history = self.history()?;
        let reconciliation = reconcile::reconcile(history, &app.prices, app.now.as_millisecond())?;
        let mut seen = HashSet::new();
        let models = params
            .models
            .iter()
            .filter(|model| seen.insert(model.as_str()))
            .filter_map(|model| {
                let rates = app.prices.rates(&pricing::Request {
                    model,
                    timestamp_ms: app.now.as_millisecond(),
                    tokens: tokens::Tokens::default(),
                    speed: None,
                    inference_geo: None,
                    web_search_requests: 0,
                })?;
                let long_prompt =
                    app.prices
                        .long_prompt(model, app.now.as_millisecond())
                        .map(|(above, long)| LongPrompt {
                            above,
                            input: long.input,
                            output: long.output,
                            cache_write_5m: long.cache_write_5m,
                            cache_write_1h: long.cache_write_1h,
                            cache_read: long.cache_read,
                        });
                let fast = app
                    .prices
                    .fast(model, app.now.as_millisecond())
                    .map(|(input, output)| FastPrices { input, output });
                Some(PriceRow {
                    model: model_of(app, model),
                    input: rates.input,
                    output: rates.output,
                    cache_write_5m: rates.cache_write_5m,
                    cache_write_1h: rates.cache_write_1h,
                    cache_read: rates.cache_read,
                    long_prompt,
                    fast,
                })
            })
            .collect();
        let out_of_line = reconciliation
            .out_of_line()
            .filter_map(|model| {
                Some(PriceDrift {
                    model: model_of(app, &model.model),
                    drift: model.drift()?,
                    sessions: model.sessions,
                })
            })
            .collect();
        let state = price_refresh::state(&history.settings()?);
        Ok(Prices {
            checked: app.prices.checked().to_string(),
            source: app.prices.source().to_owned(),
            models,
            drift: reconciliation.drift(),
            sessions_compared: reconciliation.sessions,
            out_of_line,
            downloaded_ms: state
                .downloaded_ms
                .filter(|_| !PriceTable::is_bundled(&app.prices)),
            refresh: PriceRefresh {
                enabled: state.enabled,
                checked_ms: state.checked_ms,
                outcome: state.outcome.map(|outcome| outcome.as_str().to_owned()),
                detail: state.detail,
            },
        })
    }

    fn health(&mut self, app: &App) -> Health {
        let folders = app
            .roots
            .iter()
            .map(|root| Folder {
                path: root.path.display().to_string(),
                agent: root.agent.as_str().to_owned(),
                source: match root.source {
                    RootSource::Default => "default",
                    RootSource::Environment { .. } => "environment",
                    RootSource::Added => "added",
                }
                .to_owned(),
                variable: match root.source {
                    RootSource::Environment { variable } => Some(variable.to_owned()),
                    RootSource::Default | RootSource::Added => None,
                },
                state: match roots::inspect(&root.path, root.agent) {
                    RootStatus::Found { transcripts, bytes } => {
                        FolderState::Found { transcripts, bytes }
                    }
                    RootStatus::Missing => FolderState::Missing,
                    RootStatus::Unreachable { reason } => FolderState::Unreachable { reason },
                    RootStatus::Unreadable { reason } => FolderState::Unreadable { reason },
                },
            })
            .collect();
        let history_path = app
            .history_path
            .as_ref()
            .map(|path| path.display().to_string());
        let (access, newer_schema) = match self.history() {
            Ok(history) => match history.access() {
                history::Access::ReadWrite => (Access::ReadWrite, None),
                history::Access::ReadOnly { schema } => (Access::ReadOnly, Some(schema)),
            },
            Err(_) => (Access::ReadOnly, self.too_new()),
        };
        let mut problems = lock(&self.shared).problems.clone();
        if let Err(fault) = self.history() {
            problems.push(fault.message);
        }
        let facts = self.history().ok().and_then(|history| {
            let counts = history.counts().ok()?;
            let bytes = std::fs::metadata(history.path()).map_or(0, |meta| meta.len());
            let imported = history
                .import(import::CLAUDE_USAGE)
                .ok()
                .flatten()
                .map(|import| Imported {
                    requests: import.requests,
                    imported_ms: import.imported_ms,
                });
            Some(HistoryFacts {
                bytes,
                requests: counts.requests,
                sessions: counts.sessions,
                imported,
            })
        });
        Health {
            folders,
            history_path,
            history: facts,
            cleanup_days: statusline::cleanup_period_days(app),
            access,
            newer_schema,
            problems,
        }
    }
}

fn parse<T: DeserializeOwned>(params: Value) -> Result<T, Fault> {
    serde_json::from_value(params).map_err(|error| Fault::invalid(error.to_string()))
}

fn json(value: impl Serialize) -> Result<Value, Fault> {
    serde_json::to_value(value).map_err(|error| Fault::internal(error.to_string()))
}

pub(crate) fn range(app: &App, days: &Days) -> Result<Range, Fault> {
    let day = |text: &str| {
        text.parse::<Date>()
            .map_err(|_| Fault::invalid(format!("{text} is not a day such as 2026-10-11")))
    };
    let (first, last) = (day(&days.first)?, day(&days.last)?);
    if first > last {
        return Err(Fault::invalid("The first day comes after the last"));
    }
    Ok(Range::days(first, last, &app.zone))
}

pub(crate) fn filter(names: &Names, filters: &crate::protocol::Filters) -> Result<Filter, Fault> {
    let project = match &filters.project {
        None => None,
        Some(id) => Some(
            names
                .with_id(id)
                .ok_or_else(|| Fault::invalid(format!("The history holds no project {id}")))?,
        ),
    };
    Ok(Filter {
        agent: agent_named(filters.agent.as_deref())?,
        project,
        model: filters.model.clone(),
    })
}

/// The agent a filter or a request names, by its id.
fn agent_named(id: Option<&str>) -> Result<Option<Agent>, Fault> {
    id.map(|id| {
        Agent::from_name(id).ok_or_else(|| Fault::invalid(format!("There is no agent {id}")))
    })
    .transpose()
}

/// The shared setting that records an import the person chose not to make.
const IMPORT_DISMISSED_SETTING: &str = "import_dismissed";

pub(crate) fn week_start_name(app: &App) -> &'static str {
    app::WEEKDAYS
        .iter()
        .find(|(_, day)| *day == app.week_start)
        .map_or("monday", |(name, _)| *name)
}

fn status_line_plan(app: &App, connect: bool) -> statusline::Plan {
    if connect {
        statusline::plan_connect(app)
    } else {
        statusline::plan_disconnect(app)
    }
}

fn plan_status_line(app: &App, params: &StatusLineParams) -> StatusLinePlan {
    match status_line_plan(app, params.connect) {
        statusline::Plan::Change(change) => StatusLinePlan::Change {
            path: change.path.display().to_string(),
            before: change.old_members(),
            after: change.new_members(),
            exists: change.backed_up(),
            effect: change.effect.to_owned(),
        },
        statusline::Plan::Nothing(reason) => StatusLinePlan::Nothing { reason },
        statusline::Plan::Refused(reason) => StatusLinePlan::Refused { reason },
    }
}

/// Makes the change the person saw, as long as Claude Code's settings still call for it, and says
/// whether it replaced claude-dashboard's status line.
fn apply_status_line(app: &App, params: &StatusLineApply) -> Result<bool, Fault> {
    let statusline::Plan::Change(change) = status_line_plan(app, params.connect) else {
        return Err(Fault::invalid(
            "Claude Code's settings changed since the change was shown; look at it again."
                .to_owned(),
        ));
    };
    if change.old_members() != params.before || change.new_members() != params.after {
        return Err(Fault::invalid(
            "Claude Code's settings changed since the change was shown; look at it again."
                .to_owned(),
        ));
    }
    change
        .make()
        .map_err(|reason| Fault::internal(format!("Cannot save the change: {reason}.")))?;
    Ok(change.replaces_predecessor)
}

/// A session that matches, with what its row leaves out.
pub(crate) struct Matching {
    pub row: SessionRow,
    /// Its requests added up, as the core does.
    pub totals: report::Totals,
    /// Requests its subagents made.
    pub subagent_requests: u64,
}

/// The sessions with requests in `range` that `filters` admit and that `search` finds by title,
/// id, project or folder, in `order`.
pub(crate) fn matching_sessions(
    app: &App,
    history: &History,
    range: Range,
    filters: &crate::protocol::Filters,
    search: Option<&str>,
    order: SessionOrder,
) -> Result<Vec<Matching>, Fault> {
    let names = Names::of(history);
    let filter = filter(&names, filters)?;
    let stored: HashMap<_, _> = history
        .sessions()?
        .into_iter()
        .map(|session| (session.key, session))
        .collect();
    let reported = reconcile::reported(history)?;
    let search = Search::of(search.unwrap_or_default());
    let mut matching: Vec<Matching> =
        report::sessions_matching(history, &app.prices, range, &filter)?
            .into_iter()
            .filter_map(|session| {
                let stored = stored.get(&session.session)?.clone();
                let project = names.project(session.project);
                let worktree = names.worktree(stored.folder).cloned();
                let found = search.finds(
                    [
                        Some(stored.session_id.as_str()),
                        stored.title.as_deref(),
                        Some(project.name.as_str()),
                    ]
                    .into_iter()
                    .flatten(),
                    [
                        project.path.as_deref(),
                        worktree.as_ref().map(|worktree| worktree.path.as_str()),
                    ]
                    .into_iter()
                    .flatten(),
                );
                let (reported_usd, drift) =
                    own_figure(reported.get(&session.session), &session.models);
                found.then(|| Matching {
                    row: SessionRow {
                        id: stored.session_id,
                        agent: stored.agent.as_str().to_owned(),
                        title: stored.title,
                        project,
                        worktree,
                        first_ms: session.first_ms,
                        last_ms: session.last_ms,
                        models: session
                            .models
                            .iter()
                            .map(|model| model_of(app, &model.model))
                            .collect(),
                        subagents: session.subagent_count,
                        totals: totals(&session.totals),
                        reported_usd,
                        drift,
                    },
                    totals: session.totals,
                    subagent_requests: session.subagents.requests,
                })
            })
            .collect();
    sort_sessions(&mut matching, order);
    Ok(matching)
}

/// Puts sessions in `order`; those that are equal in it, the one started last first.
fn sort_sessions(sessions: &mut [Matching], order: SessionOrder) {
    let figure = |a: &Matching, b: &Matching| match order.by {
        SessionFigure::Started => a.row.first_ms.cmp(&b.row.first_ms),
        SessionFigure::Duration => {
            let length = |session: &Matching| session.row.last_ms - session.row.first_ms;
            length(a).cmp(&length(b))
        }
        SessionFigure::Requests => a.totals.requests.cmp(&b.totals.requests),
        SessionFigure::Subagents => a.row.subagents.cmp(&b.row.subagents),
        SessionFigure::Tokens => {
            let all = |session: &Matching| {
                let tokens = session.totals.tokens;
                tokens.input
                    + tokens.output
                    + tokens.cache_read
                    + tokens.cache_write_5m
                    + tokens.cache_write_1h
            };
            all(a).cmp(&all(b))
        }
        SessionFigure::Cost => a.totals.cost.total().total_cmp(&b.totals.cost.total()),
    };
    sessions.sort_by(|a, b| {
        let by_figure = figure(a, b);
        let by_figure = if order.ascending {
            by_figure
        } else {
            by_figure.reverse()
        };
        by_figure
            .then_with(|| b.row.first_ms.cmp(&a.row.first_ms))
            .then_with(|| a.row.id.cmp(&b.row.id))
    });
}

/// The sessions added up, in one order whatever theirs is, so that the same sessions always show
/// the same cents.
fn added(sessions: &[Matching]) -> report::Totals {
    let mut parts: Vec<&Matching> = sessions.iter().collect();
    parts.sort_by(|a, b| a.row.id.cmp(&b.row.id));
    let mut sum = report::Totals::default();
    for part in parts {
        sum.merge(&part.totals);
    }
    sum
}

/// The git worktrees of the folders in `folders`, by name.
pub(crate) fn worktrees(names: &Names, folders: &BTreeSet<ProjectKey>) -> Vec<Worktree> {
    let mut found: Vec<Worktree> = folders
        .iter()
        .filter_map(|folder| names.worktree(*folder).cloned())
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.path.cmp(&b.path)));
    // Two spellings of a worktree's folder are one worktree.
    found.dedup();
    found
}

fn model_of(app: &App, id: &str) -> Model {
    Model {
        id: id.to_owned(),
        name: model_name(app, id),
    }
}

pub(crate) fn totals(totals: &report::Totals) -> Totals {
    let tokens::Tokens {
        input,
        output,
        cache_read,
        cache_write_5m,
        cache_write_1h,
    } = totals.tokens;
    let pricing::Cost {
        input: input_cost,
        output: output_cost,
        cache_read: cache_read_cost,
        cache_write_5m: five_minute_writes,
        cache_write_1h: one_hour_writes,
        web_search,
    } = totals.cost;
    Totals {
        requests: totals.requests,
        reasoning_tokens: totals.reasoning_tokens,
        cost_provenance: totals.cost_provenance().map(|provenance| match provenance {
            report::CostProvenance::Estimate => CostProvenance::Estimate,
            report::CostProvenance::Recorded => CostProvenance::Recorded,
            report::CostProvenance::Mixed => CostProvenance::Mixed,
        }),
        charged_requests: totals.charged_requests,
        charged_usd: totals.charge.cost().total(),
        charged_credits: totals.charge.credits(),
        tokens: Tokens {
            input,
            output,
            cache_read,
            cache_write_5m,
            cache_write_1h,
        },
        cost: Cost {
            total: totals.cost.total(),
            input: input_cost,
            output: output_cost,
            cache_read: cache_read_cost,
            cache_write_5m: five_minute_writes,
            cache_write_1h: one_hour_writes,
            web_search,
        },
        unpriced_requests: totals.unpriced_requests,
        per_prompt_requests: totals.per_prompt_requests,
        web_search_requests: totals.web_search_requests,
        fast_requests: totals.fast_requests,
    }
}

pub(crate) fn window_reading(app: &App, reading: &LimitSnapshot) -> WindowReading {
    let now_ms = app.now.as_millisecond();
    WindowReading {
        plan: reading.source.plan().as_str().to_owned(),
        window: reading.window.clone(),
        model: limits::weekly_model(&reading.window).map(str::to_owned),
        used_percentage: reading.used_percentage,
        resets_at_ms: reading.resets_at_ms,
        observed_ms: reading.observed_ms,
        provenance: match reading.source {
            Source::StatusLine => Provenance::Official,
            Source::CopilotSessionFiles => Provenance::Recorded,
            Source::UsageEndpoint => Provenance::Experimental,
        },
        used: reading.used,
        entitlement: reading.entitlement,
        level: match reading.level() {
            limits::Level::Normal => Level::Normal,
            limits::Level::Warning => Level::Warning,
            limits::Level::Critical => Level::Critical,
        },
        stale: reading.stale(now_ms),
        expired: reading.expired(now_ms),
    }
}

fn access(history: &History) -> Access {
    match history.access() {
        history::Access::ReadWrite => Access::ReadWrite,
        history::Access::ReadOnly { .. } => Access::ReadOnly,
    }
}

/// Claude Code's own figure for a session, and how far `models` drift from it.
fn own_figure<'a>(
    reported: Option<&HashMap<String, reconcile::Reported>>,
    models: impl IntoIterator<Item = &'a report::ModelTotals>,
) -> (Option<f64>, Option<f64>) {
    let Some(reported) = reported else {
        return (None, None);
    };
    // Summed in the models' order, so that the figure never depends on the map's order.
    let mut figures: Vec<(&String, f64)> = reported
        .iter()
        .map(|(model, figure)| (model, figure.cost_usd))
        .collect();
    figures.sort_by(|a, b| a.0.cmp(b.0));
    (
        Some(figures.into_iter().map(|(_, cost)| cost).sum()),
        reconcile::session_drift(models, reported),
    )
}
