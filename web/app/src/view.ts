// What the person is looking at: the section, the days, the filters and the open session. It is
// remembered between visits, so the dashboard reopens where it was.

import { createContext, useContext } from "react";

import type { Days, SessionFigure, SessionOrder, Show, Status } from "@agent-dashboard/protocol";

import { addDays, daySpan, monthYear } from "./format";
import { BY_COST, PROJECT_FIGURES, type ProjectOrder } from "./projects";

export const SECTIONS = [
  "overview",
  "sessions",
  "projects",
  "models",
  "limits",
  "settings",
] as const;
export type Section = (typeof SECTIONS)[number];

export const SECTION_NAMES: Record<Section, string> = {
  overview: "Overview",
  sessions: "Sessions",
  projects: "Projects",
  models: "Models",
  limits: "Limits",
  settings: "Settings",
};

export const RANGES = [
  "today",
  "7-days",
  "30-days",
  "this-month",
  "last-month",
  "all-time",
  "custom",
] as const;
export type Range = (typeof RANGES)[number];

/** How each range is named on a button of its own, and in a menu. */
export const RANGE_NAMES: Record<Range, { short: string; long: string }> = {
  today: { short: "Today", long: "Today" },
  "7-days": { short: "7 days", long: "Last 7 days" },
  "30-days": { short: "30 days", long: "Last 30 days" },
  "this-month": { short: "This month", long: "This month" },
  "last-month": { short: "Last month", long: "Last month" },
  "all-time": { short: "All time", long: "All time" },
  custom: { short: "Custom dates", long: "Custom dates…" },
};

/** The orders a list of sessions can be in. */
export const SESSION_FIGURES: readonly SessionFigure[] = [
  "started",
  "duration",
  "requests",
  "subagents",
  "tokens",
  "cost",
];

/** The session started last first. */
export const LATEST_FIRST: SessionOrder = { by: "started", ascending: false };

export interface View {
  section: Section;
  range: Range;
  /** The first and last day of custom dates. */
  dates: Days | null;
  /** An agent's id, or `null` for every agent. */
  agent: string | null;
  /** A project's id, or `null` for every project. */
  project: string | null;
  /** A model's id, or `null` for every model. */
  model: string | null;
  /** The session shown in Sessions, or `null` for the list. */
  session: string | null;
  /** What the list of sessions is searched for. */
  search: string;
  sessionOrder: SessionOrder;
  /** The first session shown in the list. */
  offset: number;
  /** What the list of projects is searched for. */
  projectSearch: string;
  projectOrder: ProjectOrder;
  /** The agents whose small projects are shown one by one. */
  opened: readonly string[];
}

export const FIRST_VIEW: View = {
  section: "overview",
  range: "30-days",
  dates: null,
  agent: null,
  project: null,
  model: null,
  session: null,
  search: "",
  sessionOrder: LATEST_FIRST,
  offset: 0,
  projectSearch: "",
  projectOrder: BY_COST,
  opened: [],
};

/** The view remembered from an earlier visit, as far as it is still a view. */
export function rememberedView(state: unknown): View {
  if (state === null || typeof state !== "object") return FIRST_VIEW;
  const saved = state as Partial<Record<keyof View, unknown>>;
  const text = (value: unknown) => (typeof value === "string" ? value : null);
  const dates = rememberedDates(saved.dates);
  const range = RANGES.find((range) => range === saved.range) ?? FIRST_VIEW.range;
  return {
    section: SECTIONS.find((section) => section === saved.section) ?? FIRST_VIEW.section,
    range: range === "custom" && dates === null ? FIRST_VIEW.range : range,
    dates,
    agent: text(saved.agent),
    project: text(saved.project),
    model: text(saved.model),
    session: text(saved.session),
    search: text(saved.search) ?? "",
    sessionOrder: rememberedOrder(saved.sessionOrder, SESSION_FIGURES) ?? FIRST_VIEW.sessionOrder,
    offset:
      typeof saved.offset === "number" && Number.isInteger(saved.offset) && saved.offset >= 0
        ? saved.offset
        : 0,
    projectSearch: text(saved.projectSearch) ?? "",
    projectOrder: rememberedOrder(saved.projectOrder, PROJECT_FIGURES) ?? FIRST_VIEW.projectOrder,
    opened: Array.isArray(saved.opened)
      ? saved.opened.filter((agent): agent is string => typeof agent === "string")
      : [],
  };
}

function rememberedOrder<F extends string>(
  value: unknown,
  figures: readonly F[],
): { by: F; ascending: boolean } | undefined {
  if (value === null || typeof value !== "object") return undefined;
  const saved = value as { by?: unknown; ascending?: unknown };
  const by = figures.find((figure) => figure === saved.by);
  return by === undefined ? undefined : { by, ascending: saved.ascending === true };
}

function rememberedDates(value: unknown): Days | null {
  if (value === null || typeof value !== "object") return null;
  const { first, last } = value as Partial<Record<keyof Days, unknown>>;
  return isDay(first) && isDay(last) && first <= last ? { first, last } : null;
}

/** Whether `value` is a day of the calendar, as `YYYY-MM-DD`. */
export function isDay(value: unknown): value is string {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
  const ms = Date.parse(`${value}T00:00:00Z`);
  return !Number.isNaN(ms) && new Date(ms).toISOString().startsWith(value);
}

/** The view showing what the surface asked for: its section from the top, with the days and
 * filters it names. */
export function shown(view: View, show: Show): View {
  return {
    ...view,
    section: show.section,
    session: null,
    offset: 0,
    range: show.range ?? view.range,
    agent: show.agent === undefined ? view.agent : show.agent,
    project: show.project === undefined ? view.project : show.project,
    model: show.model === undefined ? view.model : show.model,
  };
}

/** The days the view covers, as of the server's today. */
export function viewDays(
  { range, dates }: Pick<View, "range" | "dates">,
  status: Pick<Status, "today" | "firstDay">,
): Days {
  const last = status.today;
  switch (range) {
    case "today":
      return { first: last, last };
    case "7-days":
      return { first: addDays(last, -6), last };
    case "30-days":
      return { first: addDays(last, -29), last };
    case "this-month":
      return { first: `${last.slice(0, 8)}01`, last };
    case "last-month": {
      const end = addDays(`${last.slice(0, 8)}01`, -1);
      return { first: `${end.slice(0, 8)}01`, last: end };
    }
    case "custom":
      return dates ?? { first: last, last };
    case "all-time": {
      const first = status.firstDay ?? last;
      return { first: first < last ? first : last, last };
    }
  }
}

/** What the days the view covers are called. */
export interface RangeWords {
  /** On the button that chooses them: `Last 30 days`, `3 to 14 Nov 2026`. */
  button: string;
  /** Beside what they apply to: `last 30 days`, `November 2026`, `3 to 14 November 2026`. */
  text: string;
  /** In a sentence: `in the last 30 days`, `in November 2026`, `from 3 to 14 November 2026`. */
  phrase: string;
}

export function rangeWords(
  view: Pick<View, "range" | "dates">,
  status: Pick<Status, "today" | "firstDay">,
): RangeWords {
  const { first, last } = viewDays(view, status);
  const button = RANGE_NAMES[view.range].long;
  const text = button.toLowerCase();
  switch (view.range) {
    case "today":
    case "this-month":
      return { button, text, phrase: text };
    case "7-days":
    case "30-days":
      return { button, text, phrase: `in the ${text}` };
    case "all-time":
      return { button, text, phrase: "in all" };
    case "last-month":
      return { button, text: monthYear(first), phrase: `in ${monthYear(first)}` };
    case "custom": {
      const span = daySpan(first, last);
      return {
        button: daySpan(first, last, true),
        text: span,
        phrase: first === last ? `on ${span}` : `from ${span}`,
      };
    }
  }
}

export interface ViewState {
  view: View;
  /** Changes part of the view; a new section, range or filter starts the list from the top. */
  change: (change: Partial<View>) => void;
}

export const ViewContext = createContext<ViewState | null>(null);

export function useView(): ViewState {
  const state = useContext(ViewContext);
  if (!state) throw new Error("useView needs a ViewContext");
  return state;
}
