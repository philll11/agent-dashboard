// The projects a list shows: those a search finds, in the order chosen, with the small ones
// together while the list is in its own order.

import type { ProjectRow, Totals } from "@agent-dashboard/protocol";

import { finds } from "./search";

export const PROJECT_FIGURES = [
  "name",
  "active",
  "sessions",
  "requests",
  "tokens",
  "cost",
] as const;
export type ProjectFigure = (typeof PROJECT_FIGURES)[number];

export interface ProjectOrder {
  by: ProjectFigure;
  ascending: boolean;
}

/** The highest cost first, as the server sends them. */
export const BY_COST: ProjectOrder = { by: "cost", ascending: false };

/** Projects with a smaller share of the cost than this are grouped together. */
const SMALL_SHARE = 0.02;

/** Every token, of every kind. */
export function tokensOf(totals: Totals): number {
  const { input, output, cacheRead, cacheWrite5m, cacheWrite1h } = totals.tokens;
  return input + output + cacheRead + cacheWrite5m + cacheWrite1h;
}

/** The projects `search` finds, by name, folder or git worktree. */
export function matching(rows: readonly ProjectRow[], search: string): ProjectRow[] {
  return rows.filter((row) =>
    finds(
      search,
      [row.project.name],
      [row.project.path, ...row.worktrees.map((worktree) => worktree.path)],
    ),
  );
}

/** The projects in `order`; those that are equal in it, the highest cost first. */
export function ordered(rows: readonly ProjectRow[], order: ProjectOrder): ProjectRow[] {
  const figure: Record<Exclude<ProjectFigure, "name">, (row: ProjectRow) => number> = {
    active: (row) => row.lastMs,
    sessions: (row) => row.sessions,
    requests: (row) => row.totals.requests,
    tokens: (row) => tokensOf(row.totals),
    cost: (row) => row.totals.cost.total,
  };
  const compare = (a: ProjectRow, b: ProjectRow) =>
    order.by === "name"
      ? a.project.name.localeCompare(b.project.name, "en", { sensitivity: "base" })
      : figure[order.by](a) - figure[order.by](b);
  return [...rows].sort(
    (a, b) =>
      (order.ascending ? compare(a, b) : compare(b, a)) ||
      b.totals.cost.total - a.totals.cost.total ||
      a.project.name.localeCompare(b.project.name, "en"),
  );
}

/** The projects shown on rows of their own, and the small ones grouped together: those with less
 * than 2% of `total` each, where there is more than one of them. */
export function split(
  rows: readonly ProjectRow[],
  total: number,
): { shown: readonly ProjectRow[]; small: readonly ProjectRow[] } {
  const small = rows.filter((row) => total > 0 && row.totals.cost.total / total < SMALL_SHARE);
  return small.length > 1
    ? { shown: rows.filter((row) => !small.includes(row)), small }
    : { shown: rows, small: [] };
}

/** Several projects' figures added up. */
export interface Added {
  sessions: number;
  requests: number;
  tokens: number;
  cost: number;
  /** Requests whose cost is unknown. */
  unpriced: number;
  lastMs: number;
  /** The cost on each day with any. */
  daily: Map<string, number>;
}

export function added(rows: readonly ProjectRow[]): Added {
  const sum = (pick: (row: ProjectRow) => number) =>
    rows.reduce((total, row) => total + pick(row), 0);
  const daily = new Map<string, number>();
  for (const row of rows) {
    for (const day of row.dailyCost) daily.set(day.date, (daily.get(day.date) ?? 0) + day.usd);
  }
  return {
    sessions: sum((row) => row.sessions),
    requests: sum((row) => row.totals.requests),
    tokens: sum((row) => tokensOf(row.totals)),
    cost: sum((row) => row.totals.cost.total),
    unpriced: sum((row) => row.totals.unpricedRequests),
    lastMs: rows.reduce((last, row) => Math.max(last, row.lastMs), 0),
    daily,
  };
}
