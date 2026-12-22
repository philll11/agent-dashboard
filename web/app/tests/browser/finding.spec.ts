// Finding a project or a session: opening the small projects, searching, sorting, and choosing
// the days.

import type { Page } from "@playwright/test";

import { expect, test } from "./fixtures.ts";

/** A project small enough to be among the other projects, whose sessions have no titles. */
const SMALL = "terraform-modules";

async function chooseRange(page: Page, from: string, to: string) {
  await page.getByRole("button", { name: `Date range: ${from}` }).click();
  await page.getByRole("menuitemradio", { name: to }).click();
}

test("a small project opens from the other projects", async ({ dashboard, page }) => {
  await dashboard.open();
  await dashboard.section("Projects");
  await chooseRange(page, "Last 30 days", "All time");
  await expect(page.getByRole("link", { name: new RegExp(SMALL) })).toBeHidden();
  const others = page.getByRole("button", { name: /^Other projects/ }).first();
  await expect(others).toHaveAttribute("aria-expanded", "false");
  await others.click();
  await expect(others).toHaveAttribute("aria-expanded", "true");
  const row = page.getByRole("row", { name: new RegExp(SMALL) });
  await expect(row).toContainText(/\$\d+\.\d\d/);

  await row.getByRole("link").click();
  await expect(page.getByRole("button", { name: `Project: ${SMALL}` })).toBeVisible();
  await expect(page.getByRole("link", { name: /Untitled session/ }).first()).toBeVisible();
});

test("an untitled session is found by its project and what it cost", async ({
  dashboard,
  page,
}) => {
  await dashboard.open();
  await dashboard.section("Sessions");
  await chooseRange(page, "Last 30 days", "All time");
  await page.getByRole("searchbox", { name: "Search sessions" }).fill(SMALL);
  await expect(page.getByText(/sessions match · \$/)).toBeVisible();
  const cost = page.getByRole("columnheader", { name: "API-equivalent cost" });
  await cost.getByRole("button").click();
  await expect(cost).toHaveAttribute("aria-sort", "descending");
  await dashboard.settled();
  const costs = await page.locator("table.sessions tbody tr td.strong").allTextContents();
  const figures = costs.map((text) => Number(text.replace(/[$,]/g, "")));
  expect(figures.length).toBeGreaterThan(1);
  expect(figures).toEqual([...figures].sort((a, b) => b - a));
  await expect(page.getByRole("link", { name: /Untitled session/ }).first()).toBeVisible();
});

test("the other projects stay open, for each agent apart", async ({ dashboard, page }) => {
  await dashboard.open();
  await dashboard.section("Projects");
  const others = page.getByRole("button", { name: /^Other projects/ });
  await expect(others).toHaveCount(1);
  await others.focus();
  await page.keyboard.press("Enter");
  await expect(others).toHaveAttribute("aria-expanded", "true");
  await dashboard.check("finding-other-projects");
  await dashboard.section("Sessions");
  await dashboard.section("Projects");
  await expect(others).toHaveAttribute("aria-expanded", "true");
  await page.getByRole("button", { name: "Agent: All agents" }).click();
  await page.getByRole("menuitemradio", { name: "Claude Code" }).click();
  await expect(others).toHaveAttribute("aria-expanded", "true");
  await others.click();
  await expect(others).toHaveAttribute("aria-expanded", "false");
});

test("a project under an agent opens that agent's sessions", async ({ dashboard, page }) => {
  await dashboard.open({ state: { section: "projects", search: "nothing like this" } });
  const group = page.getByRole("rowgroup").filter({ hasText: "Copilot CLI" });
  await group.getByRole("link", { name: /^infra/ }).click();
  await expect(page.getByRole("button", { name: "Agent: Copilot CLI" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Project: infra" })).toBeVisible();
  await expect(page.getByRole("searchbox", { name: "Search sessions" })).toHaveValue("");
  await expect(page.locator("table.sessions tbody tr").first()).toBeVisible();
});

test("projects are found by name, folder and git worktree", async ({ dashboard, page }) => {
  await dashboard.open();
  await dashboard.section("Projects");
  const search = page.getByRole("searchbox", { name: "Search projects" });
  const names = page.locator("table.projects a .project-title");
  await search.fill("limit-schema");
  await expect(page.getByText(/^1 project matches · \$/)).toBeVisible();
  await expect(names).toHaveText(["agent-dashboard"]);
  await expect(page.getByRole("link", { name: /^agent-dashboard/ })).toContainText("1 worktree");

  // Nothing is grouped while a search shows what it finds.
  await search.fill("you slides");
  await expect(page.getByText(/^No project matches/)).toBeVisible();
  await search.fill("~ slides");
  await expect(names).toHaveText(["slides"]);
  await expect(page.getByRole("button", { name: /^Other projects/ })).toBeHidden();

  await search.fill("nothing like this");
  await page.getByRole("button", { name: "Clear the search" }).click();
  await expect(search).toHaveValue("");
  await expect(page.getByRole("button", { name: /^Other projects/ })).toBeVisible();
});

test("projects are sorted by any figure, within each agent", async ({ dashboard, page }) => {
  await dashboard.open();
  await dashboard.section("Projects");
  const heading = (name: string) => page.getByRole("columnheader", { name, exact: true });
  await expect(heading("Cost")).toHaveAttribute("aria-sort", "descending");
  await expect(page.getByRole("button", { name: /^Other projects/ })).toBeVisible();
  await heading("Project").getByRole("button").focus();
  await page.keyboard.press("Enter");
  await expect(heading("Project")).toHaveAttribute("aria-sort", "ascending");
  await expect(heading("Cost")).not.toHaveAttribute("aria-sort");
  await expect(page.getByRole("button", { name: /^Other projects/ })).toBeHidden();
  for (const agent of ["Claude Code", "Copilot CLI"]) {
    const group = page.getByRole("rowgroup").filter({ hasText: agent });
    const names = await group.locator("a .project-title").allTextContents();
    expect(names.length).toBeGreaterThan(2);
    expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b, "en")));
  }

  const sessions = heading("Sessions").getByRole("button");
  await sessions.click();
  await expect(heading("Sessions")).toHaveAttribute("aria-sort", "descending");
  await sessions.click();
  await expect(heading("Sessions")).toHaveAttribute("aria-sort", "ascending");
  const group = page.getByRole("rowgroup").filter({ hasText: "Claude Code" });
  const counts = await group.locator("tr:has(a) td:nth-child(4)").allTextContents();
  const figures = counts.map(Number);
  expect(figures).toEqual([...figures].sort((a, b) => a - b));
});

test("the project filter is searched from the keyboard", async ({ dashboard, page }) => {
  await dashboard.open();
  await dashboard.section("Sessions");
  const button = page.getByRole("button", { name: "Project: All projects" });
  await button.focus();
  await page.keyboard.press("ArrowDown");
  const field = page.getByRole("combobox", { name: "Search by name or folder" });
  await expect(field).toBeFocused();
  await expect(page.getByRole("option", { name: "All projects" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  // Several projects are in a folder called code.
  await page.keyboard.type("code");
  await expect(page.getByRole("status").filter({ hasText: "found" })).toHaveText(/^\d+ found$/);
  await page.keyboard.type(" infra");
  const option = page.getByRole("option");
  await expect(option).toHaveCount(1);
  await expect(option).toContainText("~/code/infra");
  await expect(field).toHaveAttribute(
    "aria-activedescendant",
    (await option.getAttribute("id")) ?? "",
  );
  await dashboard.check("finding-project-menu");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Project: infra" })).toBeFocused();
  await expect(field).toBeHidden();
  await expect(page.locator(".session-project").first()).toHaveText("infra");

  await page.keyboard.press("ArrowDown");
  await page.keyboard.type("nothing like this");
  await expect(page.getByText("No project matches.")).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(field).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(field).toBeHidden();
  await expect(page.getByRole("button", { name: "Project: infra" })).toBeFocused();
});

test("a filter that nothing passes can be cleared", async ({ dashboard, page }) => {
  await dashboard.open({
    state: { section: "sessions", agent: "copilot-cli", project: null, search: "nothing like" },
  });
  await expect(page.getByText("No session in these days matches.")).toBeVisible();
  await dashboard.check("finding-no-sessions");
  await page.getByRole("button", { name: "Clear the search and filters" }).click();
  await expect(page.getByRole("button", { name: "Agent: All agents" })).toBeVisible();
  await expect(page.getByText("Showing 1 to 12 of")).toBeVisible();
});

test("sessions start from the first page when the agent or the order changes", async ({
  dashboard,
  page,
}) => {
  await dashboard.open();
  await dashboard.section("Sessions");
  await page.getByRole("button", { name: "Next" }).click();
  await expect(page.getByText("Showing 13 to 24 of")).toBeVisible();
  await page.getByRole("columnheader", { name: "Duration" }).getByRole("button").click();
  await expect(page.getByText("Showing 1 to 12 of")).toBeVisible();
  await page.getByRole("button", { name: "Next" }).click();
  await expect(page.getByText("Showing 13 to 24 of")).toBeVisible();
  await page.getByRole("button", { name: "Agent: All agents" }).click();
  await page.getByRole("menuitemradio", { name: "Claude Code" }).click();
  await expect(page.getByText("Showing 1 to 12 of")).toBeVisible();
});

test("last month and custom dates are in every section", async ({ dashboard, page }) => {
  await dashboard.open();
  const other = page.getByRole("button", { name: /^Other dates/ });
  await other.click();
  await page.getByRole("menuitemradio", { name: "Last month" }).click();
  await expect(other).toContainText("Last month");
  await expect(page.getByText(/ · September 2026$/).first()).toBeVisible();
  await expect(
    page.getByRole("group", { name: "Date range" }).locator("[aria-pressed=true]"),
  ).toHaveCount(0);

  await dashboard.section("Projects");
  await expect(page.getByText(/ projects in September 2026 · \$/)).toBeVisible();
  await chooseRange(page, "Last month", "Custom dates…");
  const dialog = page.getByRole("dialog", { name: "Custom dates" });
  const [from, to] = [dialog.getByLabel("From"), dialog.getByLabel("To")];
  await expect(from).toBeFocused();
  await expect(from).toHaveValue("2026-09-01");
  await expect(to).toHaveValue("2026-09-30");
  await dashboard.check("finding-custom-dates");

  await from.fill("2026-10-03");
  await expect(dialog.getByRole("alert")).toHaveText("The first day is after the last.");
  await dialog.getByRole("button", { name: "Show these days" }).click();
  await expect(dialog).toBeVisible();
  await to.fill("2026-10-30");
  await expect(dialog.getByRole("alert")).toHaveText("Choose days from 31 July 2026 to today.");
  await to.fill("2026-10-08");
  await expect(dialog.getByRole("alert")).toHaveText("");
  await page.keyboard.press("Enter");
  await expect(dialog).toBeHidden();
  const button = page.getByRole("button", { name: "Date range: 3 to 8 Oct 2026" });
  await expect(button).toBeFocused();
  await expect(page.getByText(/ projects from 3 to 8 October 2026 · \$/)).toBeVisible();

  // Choosing them again starts from the days shown, and leaving it changes nothing.
  await chooseRange(page, "3 to 8 Oct 2026", "Custom dates…");
  await expect(from).toHaveValue("2026-10-03");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(button).toBeFocused();
  for (const section of ["Sessions", "Models"]) {
    await dashboard.section(section);
    await expect(button).toBeVisible();
  }
});

test("a long name stays within its column", async ({ dashboard, page }) => {
  await dashboard.open({ theme: "desktop-dark", scenario: "long-names" });
  for (const [section, name] of [
    ["Projects", ".project-title"],
    ["Sessions", ".session-project"],
  ] as const) {
    await dashboard.section(section);
    const long = page
      .locator(`tbody th ${name}`)
      .filter({ hasText: "GatewayForEveryCustomer" })
      .first();
    await expect(long).toBeVisible();
    await dashboard.settled();
    const over = await long.evaluate((element) => {
      const text = document.createRange();
      text.selectNodeContents(element);
      const cell = element.closest("th");
      const scroller = element.closest("table")?.parentElement;
      return {
        column: text.getBoundingClientRect().right - (cell?.getBoundingClientRect().right ?? 0),
        table: (scroller?.scrollWidth ?? 0) - (scroller?.clientWidth ?? 0),
      };
    });
    expect(over.column, `${section}: past the column`).toBeLessThanOrEqual(0);
    expect(over.table, `${section}: wider than the page`).toBeLessThanOrEqual(0);
  }
});

test("the Overview's projects open where they are shown whole", async ({ dashboard, page }) => {
  await dashboard.open();
  const top = page.getByRole("region", { name: "Claude Code's top projects" });
  await top.getByRole("link", { name: "Other projects" }).click();
  await expect(page.getByRole("button", { name: /^Other projects/ })).toHaveAttribute(
    "aria-expanded",
    "true",
  );

  await dashboard.section("Overview");
  await top.getByRole("link", { name: "website" }).click();
  await expect(page.getByRole("button", { name: "Project: website" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Agent: Claude Code" })).toBeVisible();
});
