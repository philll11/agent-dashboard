# Changelog

Every release of agent-dashboard, called claude-dashboard before version 2, newest first.
A release's notes on GitHub come from its section here.

## Version 2.2.0 (2026-12-23)

Every project and session can be found, with what it cost, and a git worktree counts with its repository.
Every surface has the same version number.
The binaries are not signed.

Update the command line, the desktop app and the VS Code extension together.
Once one of them has opened the history, a 2.1 surface still reads it, but records nothing new until it is updated.

### What is new

- **"Other projects" opens**, on Projects and with Enter in the terminal, and lists the small projects with all their figures.
  On the Overview, a top project opens its sessions, and "Other projects" opens Projects with that group open.
- **Search and sorting on Projects**: search by name, folder or worktree, with the matches' cost added up, and sort by any column, "Last active" included.
- **Search and sorting on Sessions**: sort by start, duration, requests, subagents, tokens or cost, search by project folder and worktree as well as title, and search the project menu.
  The summary shows what the matching sessions cost.
- **"Last month" and custom dates** in every section, and "Last month" in the terminal.

### Changed

- A git worktree's sessions count with its repository, those already in the history included, and each session names its worktree.
  A worktree that was deleted before 2.2 reads the history counts with its repository only if it was in the repository's own `.claude/worktrees` or `.worktrees`; any other stays a project of its own.
- On Windows, a folder recorded as both `c:\code\app` and `C:\code\app` is one project.
- Exports hold what the search and filters show, in the order shown, and exports of sessions and of requests have a last `worktree` column.
- A project under an agent opens Sessions with that agent chosen too.
- Long project names and folders wrap within their column, and the share bars of large projects differ in length as their shares do.

## Version 2.1.1 (2026-12-23)

Prices for the newest Claude models, and libraries past their security advisories.
Every surface has the same version number.
The binaries are not signed.

### What is new

- **Prices for Claude Opus 5.6, Sonnet 5.6, Fable 5.2 and Mythos 5.2**, with the fast-mode prices of Opus 5.6, Fable 5.2 and Mythos 5.2.
  They come with the program, so a copy whose daily price check is off prices these models too.

### Changed

- The libraries inside are past their security advisories: `serde_json` (RUSTSEC-2026-0649, 0650 and 0659), `url` (RUSTSEC-2026-0592), `cookie` (RUSTSEC-2026-0594), and `zip` in the desktop app's updater (RUSTSEC-2026-0545 and 0548 among others).
- The desktop app is built with Tauri 2.13, and dates and time zones come from jiff 1.1, with the same figures in every report.

## Version 2.1.0 (2026-11-12)

GitHub Copilot in VS Code joins Claude Code and Copilot CLI as a third agent.
Every surface has the same version number.
The binaries are not signed.

### What is new

- **Copilot in VS Code**: the sessions in VS Code's Chat view, whichever harness ran them.
  - Sessions on the Copilot harness, VS Code's default, are read from `~/.copilot` beside Copilot CLI's, with their tokens by kind and their charges.
  - Sessions on the Local harness are read from VS Code's own chat session files, in its user data folder and Insiders': one request per prompt, with its output tokens and the charge in AI credits that VS Code records from version 1.126.
  - It is in every section, filter and export, and `--agent copilot-vscode` chooses it on every report, with projects shared with the other agents by working folder.
- **Prompts without input and cache tokens**: VS Code's chat session files record a prompt's output tokens and charge alone, so every surface shows its input and cache tokens as not recorded, never as 0, and says how many prompts a total leaves out.
- **Copilot's allowance under either Copilot agent**: the monthly allowance belongs to the Copilot plan, so the Overview and Limits show it whenever either Copilot agent is in view.
- **VS Code's folder in Settings and `doctor`**: VS Code's user data folder, found from `VSCODE_PORTABLE`, `VSCODE_APPDATA` or the platform's default, or named by `AGENT_DASHBOARD_VSCODE_DATA`; Settings can add another, such as the folder of a VS Code started with `--user-data-dir`.

### Changed

- Sessions that VS Code runs on its Copilot harness belong to Copilot in VS Code, those already in the history included.
  A 2.0 surface still reads the same history and shows them as Copilot CLI's, but records nothing new until it is updated.
- The limits report's JSON has a `plan` field, `claude` or `copilot`, and its CSV a last `plan` column; `agent` says `copilot-cli` for Copilot's allowance, whichever Copilot agent recorded it.
- Exports have a last `per_prompt_requests` column, and an export of requests a last `per_prompt` column, whose prompts have empty input and cache cells.
- Of a request's records with the same tokens, the one with the larger charge wins, so a prompt's newest reading counts while its charge grows.
- A Copilot model that shares its name with one Claude Code uses is named with ", Copilot", such as "Opus 5.5, Copilot", under either Copilot agent.
- Where a column has no room for an agent's full name, the terminal shows its short name: Claude, Copilot or VS Code.
- On Windows, a project is found by its folder whatever the case of its letters.
- Days and windows add up their requests in a fixed order, so the same history always shows the same cents.
- Limits says "At the pace since 8 October" for a pace that starts on an earlier day.
- The SQLite inside agent-dashboard is 3.54.1, past a flaw through which a crafted database and write-ahead log could return stale memory (RUSTSEC-2026-0459).

## Version 2.0.0 (2026-11-07)

GitHub Copilot CLI joins Claude Code, and the dashboard becomes agent-dashboard, "Dashboard for Coding Agents", with the short name `agd`.
Every surface has the same version number.
The binaries are not signed.

### What is new

- **Copilot CLI**, read from the session files it keeps in `~/.copilot`, or under `COPILOT_HOME`:
  - its sessions, requests, models, tokens and sub-agents, in every section, filter and export, beside Claude Code's, with projects shared by working folder;
  - what each request cost, as Copilot CLI recorded it in AI credits, at $0.01 a credit, including what GitHub adds for data residency;
  - its monthly allowance, with the credits used of those the plan includes and when it resets, on the Overview, in Limits, in VS Code's strip and status bar, and in the desktop app's item;
  - a session's requests by who started them: the person's prompts, the agent on its own, or a sub-agent, and the reasoning tokens its output includes.
- **One cost across agents**: Claude Code's API-equivalent estimate and Copilot CLI's recorded charges add up to one figure, which says whether it is an estimate, recorded, or includes an estimate.
  The Overview's tiles split it by agent.
- **An agent filter** beside the project and model filters, once the history holds more than one agent: in the dashboard, as `a` in the terminal UI, and as `--agent` on every report and on `export`.
- **Plan limits by agent**: the Overview and Limits group the windows under each agent, and Limits lists Copilot CLI's session files among the sources, with nothing to connect.
- **Each agent's usage apart**: with both agents in view, cost per day stacks Claude Code against Copilot CLI, and the models, projects and top projects group under each agent with its subtotal; with one agent chosen, everything is by model.
  Claude Code and Copilot CLI are often paid for by different people, so one agent's spend never hides in the other's.
- **The glance with two agents**: VS Code's status bar reads `5h 42% · 14:20 · Copilot 4%`, and its sidebar lists each agent's usage apart.
  The desktop app's item shows the five-hour window, marked once Copilot's allowance passes 70%, and its menu lists the allowance with its AI credits and where each agent's readings come from.
- **Data folders by agent** in Settings, where an added folder says which agent's data it holds.
- **GPT and Gemini colours** for Copilot CLI's models, from the same validated palette; each family's newest version keeps its colour under both agents' ids, and a model both agents use is named with its agent where they would share a name, such as "Opus 5.5, Copilot CLI".
- **Switching from Dashboard for Claude Code**: the first time agent-dashboard opens its history, it starts from a copy of claude-dashboard's, which stays as it is.
  A Claude Code status line that still runs claude-dashboard shows as such, with a **Switch…** button, and switching brings in the plan limits claude-dashboard recorded meanwhile.
  The README says how to switch over on each machine.

### Changed

- The product is agent-dashboard everywhere: the program `agent-dashboard` and `agd`, the VS Code extension `philll11.agent-dashboard` and its `agentDashboard.*` commands and setting, the desktop app's identifier and name, the data folder `agent-dashboard`, the `AGENT_DASHBOARD_*` environment variables and the export file names.
- Exports of models and projects list each agent's rows apart, a model or project that both agents used once for each, with a last `agent` column.
- Exports gain the columns `agent`, `charge_credits`, `reasoning_tokens` and `initiator`; `claude_code_cost_usd` is `reported_session_cost_usd`, and `claude_code_version` is `agent_version`.
- Desktop apps before version 2 find no update to install, so install the new app beside the old one and remove the old one, as the README says.
- A spend limit's window lasts a calendar month, as it does in Claude Code, so its pace looks a month ahead.
- A transcript that was rewritten from its start is read again from its start.

## Version 1.1.0 (2026-10-14)

The dashboard in VS Code's panel beside the terminal, and `cld`, a short name for the program.
Every surface has the same version number.
The binaries are not signed.

### What is new

- **The dashboard in VS Code's panel**, in a **Usage dashboard** tab beside the terminal, to keep your usage in sight while you work:
  - a strip at its top shows the five-hour and weekly windows, with their levels, when they reset, and where the readings come from and how old they are;
  - beside them, the latest session in the project VS Code has open: whether it is running and for how long, its requests, tokens, API-equivalent cost and model, with a link to its detail; with no session there, the latest in any project, named by its project;
  - below the strip is the whole dashboard, with every section, filter and export, and the Overview leaves the plan limits to the strip;
  - the tab moves beside the terminal or into a sidebar and fits itself to the room, down to 320 pixels wide;
  - hidden, it stops, and shown again it paints its last figures at once, on the section and filters you left, and brings them up to date.
- **`cld`**: the shell and PowerShell installers put `cld` beside `claude-dashboard`, a short name for the same program that takes every command and option.
  Connecting Claude Code's status line through `cld` writes `claude-dashboard` into its settings, so the connection is the same whichever name made it.

### Changed

- In VS Code, the dashboard's tab fills its width to the edges, as the design draws it.
- Where a section has no room for the date range's row of buttons, such as in a sidebar, the Overview offers the date range as a menu, as the other sections do.
- A session's detail opens sooner in a long history.

## Version 1.0.0 (2026-10-14)

The first stable version: checked against WCAG 2.2 AA in every theme, measured against its performance targets on real transcripts, tested with every surface on one history and with histories of every earlier version, and published only once every file is attached.
Every surface has the same version number.
The binaries are not signed.

### What is new

- **What version 1 keeps stable**: a later version reads the history an earlier one kept, reports keep their JSON fields and CSV columns, and commands keep their options, as the README's Versions section says.
- **Accessibility**, checked against WCAG 2.2 AA in every theme, VS Code's high contrast themes included:
  - in Windows contrast themes the dashboard keeps its focus rings, chart lines and marks, level marks and switches, in the system's colours;
  - the Limits charts show as tables, as the Overview and Models charts do, and each sparkline gives screen readers its lowest, highest and latest figures;
  - in a VS Code tab 320 pixels wide everything fits the width, and only tables and charts scroll sideways;
  - VS Code's status bar and sidebar tell screen readers a plan window's level in words, such as "over 90%";
  - screen readers hear names and figures as separate words, and the Limits charts' descriptions give times as the text beside them does.
- **Releases** stay drafts until every file is attached, and every file carries a build provenance attestation, which `gh attestation verify <file> --repo philll11/claude-dashboard` checks.
  A release check then installs the published desktop app and VS Code packages and runs their end-to-end tests.
- The README says how to install the VS Code extension in a remote window, over WSL, SSH or in a container: from that window, with the package for that machine.

### Changed

- When a newer claude-dashboard has changed the history in a way this version cannot read, the dashboard says the history needs a newer claude-dashboard, `doctor` says so once, the reports stop with that reason, and the status line still prints its line.
- The desktop app checks for an update again an hour after a check that failed, and says why it failed in plain words.
- On Windows, the desktop app removes the installers its updater leaves in the temporary folder.
- Closing the desktop app's window to the notification area in its first five seconds keeps it closed, and an update found at start keeps the window hidden while its installer starts.
- Settings puts each value under its name where the window is narrow, and charts leave out the dates that would overlap on a narrow chart.
- A read that finds nothing new leaves out the folders that cannot hold transcripts, such as tool results.
- In VS Code, an export can start as soon as the one before it has finished.

### Performance

Measured on a Windows 11 computer with 20 processor threads, as medians of the benchmarks that CONTRIBUTING describes, with peak memory from the program's own first read:

| Measure | 1.67 GiB of real transcripts | The same transcripts twice, 3.34 GiB | Target |
| --- | --- | --- | --- |
| First read of every transcript | 3.9 s | 6.5 s | under 15 s for about 3 GB |
| First read of the last 7 days | 1.1 s | 1.1 s | under 3 s |
| A read that finds nothing new | 113 ms | 168 ms | under 200 ms |
| Peak memory during the first read | 28 MB | 34 MB | under 64 MB |

VS Code's extension host used 2 to 4% of one processor while claude-dashboard read 48 MiB of new transcripts, on Windows, macOS and Linux.

## Version 0.4.0 (2026-10-13)

The five-hour window at a glance from the desktop app's item in the notification area or the menu bar, exports from every surface, and newer prices between releases.
Every surface has the same version number.
The binaries are not signed.

### What is new

- **The desktop app's item in the notification area, or the menu bar on macOS**:
  - on Windows and Linux its icon shows how much of the five-hour window you have used, amber from 70% and red from 90%, and on macOS a gauge with the figure beside it;
  - its tooltip and menu give every plan window with its reset, today's API-equivalent cost and where the readings come from, and its menu opens the dashboard;
  - closing the window keeps the app running there on Windows and macOS, where Quit in its menu ends it; Settings can make closing the window quit, and on Linux that is how it starts;
  - the app can open at login, in its item without the window;
  - an update that arrives while the window is closed waits in the item's menu until you restart.
- **Export**:
  - each section of the dashboard, in VS Code and the desktop app, exports its table as CSV or JSON, for the days and filters it shows, through the system's save dialog, and Settings exports the whole history, one row per request;
  - `e` in the terminal UI exports the section shown;
  - `claude-dashboard export` writes every request, or those of the days given, to standard output, or with `--output` to a file;
  - a CSV file saved for you opens in Excel as UTF-8, and text that a spreadsheet would read as a formula stays text.
- **Newer prices**: with `claude-dashboard prices refresh on`, or the switch in Settings, the dashboard checks this project's repository for a newer price table once a day; `claude-dashboard prices update` checks at once, and `claude-dashboard prices` says which table is in use.
- `doctor` says which price table is in use and where the daily check stands.

### Changed

- The reports' `--json` and `--csv` are the dashboard's exports: the sessions and projects CSVs have every token kind and the price table after their earlier columns, every text field that needs quoting is quoted, and `sessions` lists the session started last first, as the dashboard does.
- VS Code's status bar tooltip marks a plan window over 70% with ▲, as the dashboard does.
- The terminal UI's key lines name `e export` and leave out `↑↓ move`, closing up before they leave out a key.
- The desktop app's `.deb` package needs the AppIndicator library, for its item.

## Version 0.3.0 (2026-10-12)

The dashboard in the terminal, and reports by week, by month and of the plan limits.
Every surface has the same version number.
The binaries are not signed.

### What is new

- **The terminal UI**: `claude-dashboard` on its own, in a terminal, opens the dashboard there:
  - Overview, Sessions with search and each session's detail, Projects, Models and Limits, with the same numbers as VS Code and the desktop app;
  - the keyboard alone, from 80 by 24 up, on Windows, macOS and Linux and over SSH, with `?` listing the keys;
  - the range, project and model filters, and every chart as a table;
  - new transcripts read every minute, and at once with `R`, with the numbers updating in place;
  - colours for a light or a dark terminal, which it asks the terminal about or `CLAUDE_DASHBOARD_THEME` chooses, and under `NO_COLOR` none at all, with the models told apart by pattern.
- `claude-dashboard weekly` and `claude-dashboard monthly`: requests, tokens and API-equivalent cost per week and per calendar month, with `--json` and `--csv`.
- `claude-dashboard limits`: each plan window's use, reset, source and age, and the recent five-hour windows, with `--json` and `--csv`.
- The reports and `doctor` use colours made for a light background in a light terminal.
- The Models section of the terminal UI lists each model's fast-mode prices.

### Changed

- On a first run, every surface shows the newest days within seconds, while older history is still read.
- Quitting the desktop app or the terminal UI during a read takes a moment, and VS Code's server ends without being stopped by force; the next read carries on where the last one stopped.
- A transcript whose read stopped partway is read on to its end the next time.
- Projects whose folders end in the same names are told apart by as many folders before them as it takes, such as `smoke/app/workspace` and `matrix/app/workspace`.
- On Windows, the reports and `doctor` write in 24-bit colour in every console, the console host included.
- On Windows, a status line that wraps your own runs it in Git Bash, as Claude Code does, and never in WSL's `bash`.

## Version 0.2.0 (2026-10-12)

The desktop app: the dashboard in a window of its own, on Windows, macOS and Linux.
Every surface has the same version number.
The binaries are not signed: Windows SmartScreen asks once before a downloaded installer runs, and macOS once before the app opens.

### What is new

- **Dashboard for Claude Code**, the desktop app, for Windows, macOS and Linux, on x64 and arm64:
  - the dashboard's sections in a sidebar, with where the history stands at its foot, in IBM Plex, the design's typeface;
  - a window that is light or dark as the system is, keeps its size and place, and comes forward when the app is opened again;
  - updates from later releases, signed and checked before installing, either by themselves or when you choose;
  - a per-user installer for Windows, a disk image for macOS, and an AppImage and a `.deb` package for Linux, attached to this release.
- `claude-dashboard app` opens the desktop app, at a section when you name one.
- A history that a newer version has upgraded says where that version is: in VS Code, the releases page; in the desktop app, its update.

### Changed

- The project filter shows "All projects" in the dashboard's own typeface, as the design does; project names stay in the monospace one.

### Not in this release

- The terminal UI, and the desktop app's tray and menu bar item.

## Version 0.1.1 (2026-10-11)

The dashboard in VS Code, and the server behind it.
Every surface has the same version number.
The binaries are not signed.

### What is new

- **Dashboard for Claude Code**, the VS Code extension, for VS Code 1.126 or later, Cursor, Windsurf and VSCodium:
  - the five-hour window and when it resets in the status bar, or today's API-equivalent cost before plan limits are recorded, with every window in its tooltip;
  - plan limits, today by model, this week and the week's top projects in its sidebar, each opening its section of the dashboard;
  - the dashboard in an editor tab: Overview, Sessions with each session's detail, Projects, Models, Limits and Settings, in your colour theme, high contrast included;
  - a walkthrough to record plan limits, bring in claude-usage history and choose data folders;
  - a package for each platform with its `claude-dashboard` program, attached to this release: Windows, macOS, Linux and Alpine, on x64 and arm64; install one with **Extensions: Install from VSIX…** or `code --install-extension`.
- `claude-dashboard serve --stdio`, which the extension runs to read Claude Code's transcripts and answer the dashboard.
- Settings that every surface shares, kept in the history: the data folders you add, your time zone and the first day of the week.
- Each subagent's agent type, such as `Explore`, read from what Claude Code records beside its transcript.
- Cache writes priced by how long they are kept, the long-prompt price tier, and the pace of each plan window.

### Changed

- The history moves to schema 5 the first time this version opens it; 0.1.0-alpha.1 then opens it read-only and asks to be updated.
- A status line connected from VS Code runs a copy of `claude-dashboard` kept with the history, so that updates to the extension never break it.
- `statusline connect` names a program whose path has spaces: from your home folder (`~/…`) on Windows, and in quotes on macOS and Linux.

### Not in this release

- The desktop app and the terminal UI.
- Reading the usage endpoint's login from the macOS Keychain has not been tried on a Mac yet.

## Version 0.1.0-alpha.1 (2026-10-11)

The first pre-release: the `claude-dashboard` command for Windows, macOS and Linux, on x64 and arm64.
The binaries are not signed yet.
The shell and PowerShell installers below download them without the mark a browser adds, so Windows SmartScreen and macOS Gatekeeper do not warn about them; an archive downloaded in a browser gets that warning.
Windows Smart App Control, where it is on, blocks unsigned programs however they arrive.

### What it does

- Reads Claude Code's transcripts into a history of its own, which keeps every request after Claude Code deletes its transcripts; a first read of 3 GB takes a few seconds.
- Reports requests, tokens and API-equivalent cost by day, model, session and project: `today`, `daily`, `models`, `sessions` and `projects`, each with `--json` and `--csv`.
- Prices every request from a dated table of Anthropic's API prices, and checks the result against the costs Claude Code reports for each session.
- Records your plan limits from Claude Code's status line, once `claude-dashboard statusline connect` makes it the status line command.
- Fills the gaps from Anthropic's undocumented usage endpoint once `claude-dashboard limits endpoint on` turns it on; it is experimental, and what it asks you to agree to includes what Anthropic's terms say about Claude Code's login.
- Brings in the history of the claude-usage dashboard with `claude-dashboard import claude-usage`.
- `claude-dashboard doctor` checks what it can find and read.

### Checked on real data

- Daily tokens match ccusage 20.0.24 exactly on 25 of the last 29 days.
  On the other four, a few thousand tokens differ: a model fallback and a response cut off mid-stream, whose tokens claude-dashboard counts and ccusage does not, and a response streamed across midnight, which claude-dashboard counts on the day it started.
- API-equivalent costs agree with Claude Code's own session costs within 0.2%.
- The days brought in from claude-usage match its database exactly.

### Not in this release

- The desktop app, the VS Code extension and the terminal UI.
- Reading the usage endpoint's login from the macOS Keychain has not been tried on a Mac yet.
