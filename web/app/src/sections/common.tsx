// What every section shares: its heading and filters, the days it covers, and how totals read.

import {
  type MouseEvent,
  type ReactNode,
  useEffect,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import type { CostProvenance, Days, Filters, Overview, Totals } from "@agent-dashboard/protocol";

import { AGENTS, type AgentOverview, recordsCharges } from "../agents";

import { useHost, useStatus } from "../context";
import { useRequest } from "../data";
import { fullDate, grouped, money } from "../format";
import { type Series, seriesOf } from "../models";
import { finds } from "../search";
import {
  type Choice,
  type Found,
  keepInPage,
  Picker,
  SearchPicker,
  Segmented,
} from "../ui/controls";
import { Warning } from "../ui/icons";
import { toTop } from "../ui/scroll";
import {
  isDay,
  type Range,
  RANGE_NAMES,
  RANGES,
  type RangeWords,
  rangeWords,
  useView,
  viewDays,
} from "../view";

/** The days the view covers. */
export function useDays(): Days {
  const status = useStatus();
  const { view } = useView();
  return viewDays(view, status);
}

/** What the days the view covers are called. */
export function useRange(): RangeWords {
  const status = useStatus();
  const { view } = useView();
  return rangeWords(view, status);
}

/** What an export of `count` rows of `noun`s holds, for its menu: `All 6 projects in the last 30
 * days`, `All 214 sessions that match`. */
export function useExportScope(count: number, one: string, many: string, after?: string): string {
  const { view } = useView();
  const { phrase } = useRange();
  const what = `${grouped(count)} ${count === 1 ? one : many}`;
  if (after) return `All ${what} ${after}`;
  return view.range === "all-time" ? `All ${what}` : `All ${what} ${phrase}`;
}

/** What an export of the days holds, for its menu: `Every day with requests in the last 30
 * days`. */
export function useDaysScope(): string {
  const { view } = useView();
  const status = useStatus();
  const { phrase } = useRange();
  if (view.range === "today") return "Today's requests, in one row";
  if (view.range === "all-time") {
    return status.firstDay
      ? `Every day with requests since ${fullDate(status.firstDay)}`
      : "Every day with requests";
  }
  return `Every day with requests ${phrase}`;
}

/** Opens the sessions of a project, of `agent` alone where the project is listed under one. */
export function useOpenProject(): (
  project: string,
  agent: string | null,
) => (event: MouseEvent) => void {
  const { change } = useView();
  return (project, agent) => (event) => {
    event.preventDefault();
    change({ section: "sessions", session: null, project, agent, search: "" });
    toTop();
  };
}

/** A section's heading, with a line about what it shows and its filters. In VS Code the tab
 * names the section, so the heading is for screen readers only. */
export function SectionHead({
  title,
  summary,
  children,
}: {
  title: string;
  summary?: ReactNode;
  children?: ReactNode;
}) {
  const host = useHost();
  if (host.surface === "vscode" && !summary && !children) {
    return <h1 className="visually-hidden">{title}</h1>;
  }
  return (
    <div className="section-head">
      <div className="section-titles">
        <h1 className={host.surface === "desktop" ? undefined : "visually-hidden"}>{title}</h1>
        {summary && <span className="subtitle">{summary}</span>}
      </div>
      <div className="filters">{children}</div>
    </div>
  );
}

/** The ranges with a button of their own, where there is room for a row of them. */
const RANGE_BUTTONS: Choice<Range>[] = (
  ["today", "7-days", "30-days", "this-month", "all-time"] as const
).map((range) => ({ value: range, label: RANGE_NAMES[range].short }));

const RANGE_MENU: Choice<Range>[] = RANGES.map((range) => ({
  value: range,
  label: RANGE_NAMES[range].long,
  asks: range === "custom",
}));

/** The ranges without a button of their own. */
const OTHER_RANGES = RANGE_MENU.filter(
  (choice) => !RANGE_BUTTONS.some((button) => button.value === choice.value),
);

/** The date range as a row of buttons, or as a menu where the section has no room for the row. */
export function RangeButtons() {
  const { view, change } = useView();
  return (
    <>
      <div className="range-buttons">
        <Segmented
          label="Date range"
          value={view.range}
          choices={RANGE_BUTTONS}
          onChange={(range) => {
            change({ range });
          }}
        />
        <RangePicker label="Other dates" choices={OTHER_RANGES} beside />
      </div>
      <div className="range-menu">
        <RangeMenu />
      </div>
    </>
  );
}

/** The date range as a menu. */
export function RangeMenu() {
  return <RangePicker label="Date range" choices={RANGE_MENU} />;
}

/** A menu of date ranges, with the two fields that custom dates are chosen in. */
function RangePicker({
  label,
  choices,
  beside = false,
}: {
  label: string;
  choices: readonly Choice<Range>[];
  /** Beside the buttons of the other ranges, of which one button is drawn as chosen. */
  beside?: boolean;
}) {
  const { view, change } = useView();
  const { button } = useRange();
  const [asking, setAsking] = useState(false);
  const place = useRef<HTMLDivElement>(null);
  const active = choices.some((choice) => choice.value === view.range);
  const leave = () => {
    setAsking(false);
    place.current?.querySelector("button")?.focus();
  };
  return (
    <div ref={place} className="picker">
      <Picker
        label={label}
        value={view.range}
        choices={choices}
        text={active ? button : label}
        active={beside && active}
        onChange={(range) => {
          if (range === "custom") setAsking(true);
          else change({ range });
        }}
      />
      {asking && (
        <DatesDialog
          onLeave={leave}
          onClose={() => {
            setAsking(false);
          }}
          onChoose={(dates) => {
            leave();
            change({ range: "custom", dates });
          }}
        />
      )}
    </div>
  );
}

/** Asks for the first and last day to show, within the days of the history. */
function DatesDialog({
  onLeave,
  onClose,
  onChoose,
}: {
  /** The person leaves it from the keyboard, so the focus goes back to its button. */
  onLeave: () => void;
  /** The person goes on elsewhere. */
  onClose: () => void;
  onChoose: (dates: Days) => void;
}) {
  const status = useStatus();
  const days = useDays();
  const [first, setFirst] = useState(days.first);
  const [last, setLast] = useState(days.last);
  const [tried, setTried] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const problemId = useId();
  const start = status.firstDay ?? undefined;
  const complete = isDay(first) && isDay(last);
  const problem = !complete
    ? "Choose the first and the last day."
    : first > last
      ? "The first day is after the last."
      : (start !== undefined && first < start) || last > status.today
        ? `Choose days from ${start === undefined ? "the start of the history" : fullDate(start)} to today.`
        : undefined;
  // A day still being typed is no mistake yet.
  const told = problem !== undefined && (tried || complete) ? problem : undefined;

  useLayoutEffect(() => {
    keepInPage(form.current);
    form.current?.querySelector("input")?.focus();
  }, []);

  const close = useEffectEvent(onClose);
  useEffect(() => {
    const outside = (event: PointerEvent) => {
      if (!form.current?.contains(event.target as Node)) close();
    };
    document.addEventListener("pointerdown", outside);
    return () => {
      document.removeEventListener("pointerdown", outside);
    };
  }, []);

  const day = (label: string, value: string, set: (value: string) => void) => (
    <label className="field">
      <span>{label}</span>
      <input
        type="date"
        min={start}
        max={status.today}
        value={value}
        aria-invalid={told !== undefined}
        aria-describedby={told === undefined ? undefined : problemId}
        onChange={(event) => {
          set(event.target.value);
        }}
      />
    </label>
  );
  return (
    <form
      ref={form}
      role="dialog"
      aria-label="Custom dates"
      className="menu dates"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        setTried(true);
        if (problem === undefined) onChoose({ first, last });
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.preventDefault();
        onLeave();
      }}
      onBlur={(event) => {
        if (event.relatedTarget && !event.currentTarget.contains(event.relatedTarget)) onClose();
      }}
    >
      <div className="date-fields">
        {day("From", first, setFirst)}
        {day("To", last, setLast)}
      </div>
      <p id={problemId} role="alert" className={told ? "note problem" : "visually-hidden"}>
        {told && <Warning size={14} className="warning-mark" />}
        {told}
      </p>
      <button type="submit" className="button primary">
        Show these days
      </button>
    </form>
  );
}

/** The agent picker, once the history holds more than one agent, or while one is chosen. */
export function AgentMenu() {
  const { view, change } = useView();
  const choices = useRequest("choices", null).data;
  const known = choices?.agents ?? [];
  if (known.length < 2 && view.agent === null) return null;
  const agents: Choice<string | null>[] = [
    { value: null, label: "All agents" },
    ...known.map((agent) => ({ value: agent.id, label: agent.name })),
  ];
  if (view.agent !== null && !agents.some((choice) => choice.value === view.agent)) {
    agents.push({ value: view.agent, label: view.agent });
  }
  return (
    <Picker
      label="Agent"
      value={view.agent}
      choices={agents}
      onChange={(agent) => {
        change({ agent });
      }}
    />
  );
}

/** The project picker, searched by name or folder. */
export function ProjectMenu() {
  const { view, change } = useView();
  const choices = useRequest("choices", null).data;
  const projects: Found<string | null>[] = (choices?.projects ?? []).map((project) => ({
    id: project.id,
    value: project.id,
    label: project.name,
    folder: project.path ? shortPath(project.path) : undefined,
  }));
  if (view.project !== null && !projects.some((choice) => choice.value === view.project)) {
    projects.push({ id: view.project, value: view.project, label: view.project });
  }
  return (
    <SearchPicker
      label="Project"
      placeholder="Search by name or folder"
      none="No project matches."
      value={view.project}
      all={{ id: "all", value: null, label: "All projects" }}
      choices={projects}
      finds={(search, choice) => finds(search, [choice.label], [choice.folder])}
      onChange={(project) => {
        change({ project });
      }}
    />
  );
}

export function ModelMenu() {
  const { view, change } = useView();
  const choices = useRequest("choices", null).data;
  const models: Choice<string | null>[] = [
    { value: null, label: "All models" },
    ...(choices?.models ?? []).map((model) => ({ value: model.id, label: model.name })),
  ];
  if (view.model !== null && !models.some((choice) => choice.value === view.model)) {
    models.push({ value: view.model, label: view.model });
  }
  return (
    <Picker
      label="Model"
      value={view.model}
      choices={models}
      onChange={(model) => {
        change({ model });
      }}
    />
  );
}

/** The filters the view holds, as the server takes them. */
export function useFilters(): {
  agent: string | null;
  project: string | null;
  model: string | null;
} {
  const { view } = useView();
  return { agent: view.agent, project: view.project, model: view.model };
}

/** The agents the view covers: the one chosen, or every agent in the history. */
export function useAgents(): string[] {
  const { view } = useView();
  const choices = useRequest("choices", null).data;
  if (view.agent !== null) return [view.agent];
  return choices?.agents.map((agent) => agent.id) ?? [];
}

/** Each agent's figures for `days` under `filters`, in the agents' order, while the view covers
 * more than one agent: usage is then split by agent before anything else, since each agent may be
 * paid for by someone else. `undefined` while the view covers one agent; empty until every answer
 * is in. */
export function useByAgent(days: Days, filters: Filters): AgentOverview[] | undefined {
  const agents = useAgents();
  const split = agents.length > 1;
  const asked = (agent: string) => split && agents.includes(agent);
  // One request per agent this version knows, always in the same order, each asked while its
  // agent is in view.
  const answers: Record<string, Overview | undefined> = {
    "claude-code": useRequest(
      "overview",
      { days, filters: { ...filters, agent: "claude-code" } },
      asked("claude-code"),
    ).data,
    "copilot-cli": useRequest(
      "overview",
      { days, filters: { ...filters, agent: "copilot-cli" } },
      asked("copilot-cli"),
    ).data,
    "copilot-vscode": useRequest(
      "overview",
      { days, filters: { ...filters, agent: "copilot-vscode" } },
      asked("copilot-vscode"),
    ).data,
  };
  if (!split) return undefined;
  const shown = AGENTS.filter((agent) => agents.includes(agent));
  const groups: AgentOverview[] = shown.flatMap((agent) => {
    const overview = answers[agent];
    return overview ? [{ agent, overview }] : [];
  });
  return groups.length === shown.length ? groups : [];
}

/** Where the costs of `totals` come from; without any cost, where the agents in view would take
 * theirs from: Claude Code from estimates, the Copilot agents from their recorded charges. */
export function useProvenance(totals: Totals | undefined): CostProvenance {
  const agents = useAgents();
  if (totals?.costProvenance) return totals.costProvenance;
  const charges = agents.some((agent) => recordsCharges(agent));
  const estimates = agents.some((agent) => !recordsCharges(agent));
  if (!charges) return "estimate";
  return estimates ? "mixed" : "recorded";
}

/** A cost's badge, by where it comes from. */
export const PROVENANCE_BADGE: Record<CostProvenance, string> = {
  estimate: "Estimate",
  recorded: "Recorded",
  mixed: "Includes estimate",
};

/** What a cost is, after its figure in a summary: `$148.37 API-equivalent`. */
export const COST_WORDS: Record<CostProvenance, string> = {
  estimate: "API-equivalent",
  recorded: "recorded",
  mixed: "including estimates",
};

/** What a cost is called, by where it comes from: `API-equivalent cost` while it is all
 * estimate. */
export function costName(provenance: CostProvenance): string {
  return provenance === "estimate" ? "API-equivalent cost" : "Cost";
}

/** What a cost is called at the head of a column, where it breaks between its words alone. */
export function CostHeading({ provenance }: { provenance: CostProvenance }) {
  if (provenance !== "estimate") return "Cost";
  return (
    <span>
      <span className="nowrap">API-equivalent</span> cost
    </span>
  );
}

/** Where a cost comes from, for a subtitle. */
export function costSource(provenance: CostProvenance): string {
  switch (provenance) {
    case "estimate":
      return "Estimate at Anthropic's list prices";
    case "recorded":
      return "As Copilot recorded it";
    case "mixed":
      return "Includes an estimate at Anthropic's list prices";
  }
}

/** A working folder as the design shows it: the home folder as `~`. */
export function shortPath(path: string): string {
  return path
    .replace(/^\/(home|Users)\/[^/]+(?=\/|$)/, "~")
    .replace(/^[A-Za-z]:\\Users\\[^\\]+(?=\\|$)/, "~");
}

/** A count the agent does not record, such as a VS Code prompt's input tokens, which never shows
 * as 0. */
export function NotRecorded() {
  return (
    <>
      <span aria-hidden="true" className="muted">
        –
      </span>
      <span className="visually-hidden">not recorded</span>
    </>
  );
}

/** Whether every request of `totals` is a prompt from VS Code's chat session files, whose input
 * and cache tokens are not recorded. */
export function onlyPrompts(totals: Totals): boolean {
  return totals.requests > 0 && totals.perPromptRequests === totals.requests;
}

/** What the token figures leave out where some requests are VS Code's prompts. */
export function promptsNote(prompts: number): string {
  return `VS Code's chat session files record a prompt's output tokens and charge alone, so the input and cache tokens leave out ${grouped(prompts)} ${prompts === 1 ? "prompt" : "prompts"}.`;
}

/** The share of input tokens read from the prompt cache. */
export function cacheShare(totals: Totals): number {
  const { input, cacheRead, cacheWrite5m, cacheWrite1h } = totals.tokens;
  const all = input + cacheRead + cacheWrite5m + cacheWrite1h;
  return all > 0 ? cacheRead / all : 0;
}

/** A cost, saying when some requests could not be priced: `$5.05 + unpriced`. */
export function costText(totals: Totals): string {
  if (totals.requests > 0 && totals.unpricedRequests === totals.requests) return "Unpriced";
  return totals.unpricedRequests > 0
    ? `${money(totals.cost.total)} + unpriced`
    : money(totals.cost.total);
}

/** A change as a signed whole percentage, with a real minus sign: `+12%`, `−8%`. */
export function signedPercent(now: number, before: number): string | undefined {
  if (before <= 0) return undefined;
  const change = Math.round(((now - before) / before) * 100);
  return `${change >= 0 ? "+" : "−"}${String(Math.abs(change))}%`;
}

/** The colour series of every model, the same whatever the filters: each family's newest model in
 * the history gets the family's colour. */
export function useSeries(): Map<string, Series> {
  const choices = useRequest("choices", null).data;
  return useMemo(() => seriesOf(choices?.models.map((model) => model.id) ?? []), [choices]);
}
