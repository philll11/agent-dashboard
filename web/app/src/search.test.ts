import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { finds, shownPath } from "./search";

interface Examples {
  projects: { name: string; path: string | null; worktrees: string[] }[];
  searches: { search: string; finds: string[] }[];
  paths: [path: string, shown: string][];
}

const examples = JSON.parse(
  readFileSync(new URL("../../../design/search.json", import.meta.url), "utf8"),
) as Examples;

describe("a search", () => {
  it.each(examples.searches)("for $search finds $finds", ({ search, finds: found }) => {
    const names = examples.projects
      .filter((project) => finds(search, [project.name], [project.path, ...project.worktrees]))
      .map((project) => project.name);
    expect(names).toEqual(found);
  });

  it.each(examples.paths)("sees the folder %s as %s", (path, shown) => {
    expect(shownPath(path)).toBe(shown);
  });
});
