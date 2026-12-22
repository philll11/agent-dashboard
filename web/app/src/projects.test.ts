import { describe, expect, it } from "vitest";

import type { ProjectRow } from "@agent-dashboard/protocol";

import { added, matching, ordered, type ProjectFigure, split } from "./projects";

function row(
  name: string,
  cost: number,
  figures: { sessions?: number; requests?: number; input?: number; lastMs?: number } = {},
  worktrees: string[] = [],
): ProjectRow {
  const { sessions = 1, requests = 1, input = 0, lastMs = 0 } = figures;
  return {
    project: { id: `id-${name}`, name, path: `/home/you/code/${name}` },
    worktrees: worktrees.map((worktree) => ({
      name: worktree,
      path: `/home/you/code/.worktrees/${worktree}`,
    })),
    sessions,
    lastMs,
    totals: {
      requests,
      tokens: { input, output: 0, cacheRead: 0, cacheWrite5m: 0, cacheWrite1h: 0 },
      cost: {
        total: cost,
        input: cost,
        output: 0,
        cacheRead: 0,
        cacheWrite5m: 0,
        cacheWrite1h: 0,
        webSearch: 0,
      },
      unpricedRequests: 0,
      perPromptRequests: 0,
      webSearchRequests: 0,
      fastRequests: 0,
      reasoningTokens: 0,
      costProvenance: "estimate",
      chargedRequests: 0,
      chargedUsd: 0,
      chargedCredits: 0,
    },
    dailyCost: [{ date: "2026-10-10", usd: cost }],
  };
}

const names = (rows: readonly ProjectRow[]) => rows.map((each) => each.project.name);

const ROWS = [
  row("app", 90, { sessions: 2, requests: 50, input: 10, lastMs: 3 }, ["fix-login"]),
  row("Website", 8, { sessions: 9, requests: 20, input: 30, lastMs: 1 }),
  row("notes", 1, { sessions: 2, requests: 70, input: 20, lastMs: 2 }),
  row("blog", 1, { sessions: 1, requests: 5, input: 5, lastMs: 4 }),
];

describe("the projects a list shows", () => {
  it("are found by a git worktree as well", () => {
    expect(names(matching(ROWS, "login"))).toEqual(["app"]);
    expect(names(matching(ROWS, ""))).toEqual(names(ROWS));
  });

  it.each<[ProjectFigure, string[]]>([
    ["name", ["Website", "notes", "blog", "app"]],
    ["active", ["blog", "app", "notes", "Website"]],
    // Those that are equal come with the highest cost first.
    ["sessions", ["Website", "app", "notes", "blog"]],
    ["requests", ["notes", "app", "Website", "blog"]],
    ["tokens", ["Website", "notes", "app", "blog"]],
    ["cost", ["app", "Website", "blog", "notes"]],
  ])("are in the order of their %s", (by, order) => {
    expect(names(ordered(ROWS, { by, ascending: false }))).toEqual(order);
  });

  it("turn round when the smallest comes first, but for those that are equal", () => {
    expect(names(ordered(ROWS, { by: "sessions", ascending: true }))).toEqual([
      "blog",
      "app",
      "notes",
      "Website",
    ]);
    expect(names(ROWS)).toEqual(["app", "Website", "notes", "blog"]);
  });

  it("put the small ones together where there are several", () => {
    const { shown, small } = split(ROWS, 100);
    expect([names(shown), names(small)]).toEqual([
      ["app", "Website"],
      ["notes", "blog"],
    ]);
    expect(split(ROWS.slice(0, 3), 99).small).toEqual([]);
    expect(split(ROWS, 0).small).toEqual([]);
  });

  it("add up", () => {
    const sum = added(ROWS);
    expect(sum).toMatchObject({ sessions: 14, requests: 145, tokens: 65, cost: 100, lastMs: 4 });
    expect([...sum.daily]).toEqual([["2026-10-10", 100]]);
    expect(added([])).toMatchObject({ sessions: 0, cost: 0, lastMs: 0 });
  });
});
