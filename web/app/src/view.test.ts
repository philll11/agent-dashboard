import { describe, expect, it } from "vitest";

import { FIRST_VIEW, isDay, rangeWords, rememberedView, viewDays } from "./view";

const STATUS = { today: "2026-10-10", firstDay: "2026-07-31" };

describe("the days a view covers", () => {
  it("are those of its range, as of today", () => {
    const days = (range: (typeof FIRST_VIEW)["range"]) => viewDays({ range, dates: null }, STATUS);
    expect(days("today")).toEqual({ first: "2026-10-10", last: "2026-10-10" });
    expect(days("7-days")).toEqual({ first: "2026-10-04", last: "2026-10-10" });
    expect(days("30-days")).toEqual({ first: "2026-09-11", last: "2026-10-10" });
    expect(days("this-month")).toEqual({ first: "2026-10-01", last: "2026-10-10" });
    expect(days("last-month")).toEqual({ first: "2026-09-01", last: "2026-09-30" });
    expect(days("all-time")).toEqual({ first: "2026-07-31", last: "2026-10-10" });
  });

  it("are the whole month before, over a year's end and in a leap year", () => {
    const lastMonth = (today: string) =>
      viewDays({ range: "last-month", dates: null }, { ...STATUS, today });
    expect(lastMonth("2027-01-31")).toEqual({ first: "2026-12-01", last: "2026-12-31" });
    expect(lastMonth("2028-03-01")).toEqual({ first: "2028-02-01", last: "2028-02-29" });
  });

  it("are the dates chosen", () => {
    const dates = { first: "2026-08-03", last: "2026-08-14" };
    expect(viewDays({ range: "custom", dates }, STATUS)).toEqual(dates);
    // Dates chosen earlier wait while another range shows.
    expect(viewDays({ range: "today", dates }, STATUS).first).toBe("2026-10-10");
  });
});

describe("what the days are called", () => {
  const words = (range: (typeof FIRST_VIEW)["range"], first = "", last = "") =>
    rangeWords({ range, dates: first === "" ? null : { first, last } }, STATUS);

  it("reads as a button, a label and part of a sentence", () => {
    expect(words("today")).toEqual({ button: "Today", text: "today", phrase: "today" });
    expect(words("30-days")).toEqual({
      button: "Last 30 days",
      text: "last 30 days",
      phrase: "in the last 30 days",
    });
    expect(words("this-month").phrase).toBe("this month");
    expect(words("all-time").phrase).toBe("in all");
    expect(words("last-month")).toEqual({
      button: "Last month",
      text: "September 2026",
      phrase: "in September 2026",
    });
  });

  it("names custom dates by what they do not share", () => {
    expect(words("custom", "2026-10-03", "2026-10-08")).toEqual({
      button: "3 to 8 Oct 2026",
      text: "3 to 8 October 2026",
      phrase: "from 3 to 8 October 2026",
    });
    expect(words("custom", "2026-10-03", "2026-10-03").phrase).toBe("on 3 October 2026");
    expect(words("custom", "2026-09-28", "2026-10-08").button).toBe("28 Sep to 8 Oct 2026");
    expect(words("custom", "2025-12-28", "2026-01-03").text).toBe(
      "28 December 2025 to 3 January 2026",
    );
  });
});

describe("a view remembered from an earlier visit", () => {
  it("comes back whole", () => {
    const view = {
      ...FIRST_VIEW,
      section: "projects",
      range: "custom",
      dates: { first: "2026-08-03", last: "2026-08-14" },
      sessionOrder: { by: "cost", ascending: true },
      projectSearch: "infra",
      projectOrder: { by: "active", ascending: false },
      opened: ["claude-code"],
    };
    expect(rememberedView(JSON.parse(JSON.stringify(view)))).toEqual(view);
  });

  it("falls back where a part is missing or not a choice", () => {
    expect(rememberedView({ section: "sessions" })).toEqual({ ...FIRST_VIEW, section: "sessions" });
    expect(
      rememberedView({
        range: "custom",
        dates: { first: "2026-08-14", last: "2026-08-03" },
        sessionOrder: { by: "colour", ascending: true },
        projectOrder: "cost",
        opened: [1, "copilot-cli"],
      }),
    ).toEqual({ ...FIRST_VIEW, opened: ["copilot-cli"] });
  });

  it("knows a day of the calendar", () => {
    expect(["2026-10-10", "2028-02-29"].every(isDay)).toBe(true);
    expect(["", "2026-02-29", "2026-13-01", "10/10/2026", null].some(isDay)).toBe(false);
  });
});
