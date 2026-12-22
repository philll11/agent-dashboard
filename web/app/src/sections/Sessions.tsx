// Sessions: every session in the chosen days, a page at a time, in the order chosen; each opens its
// detail.

import type { MouseEvent } from "react";

import type { Model, SessionRow } from "@agent-dashboard/protocol";

import { useStatus } from "../context";
import { useKept, useRequest } from "../data";
import { agentName } from "../agents";
import { compact, dayAndTime, duration, grouped, money } from "../format";
import { seriesFill } from "../models";
import { isRunning } from "../sessions";
import { tokensOf } from "../projects";
import { SearchField, SortHeading } from "../ui/controls";
import { Check, Warning } from "../ui/icons";
import { Pill, TableScroll } from "../ui/panels";
import { toTop } from "../ui/scroll";
import { useNow } from "../ui/time";
import { useView } from "../view";
import {
  AgentMenu,
  COST_WORDS,
  CostHeading,
  costText,
  ModelMenu,
  ProjectMenu,
  promptsNote,
  RangeMenu,
  SectionHead,
  useAgents,
  useDays,
  useFilters,
  useExportScope,
  useProvenance,
  useRange,
  useSeries,
} from "./common";
import { ExportMenu } from "../exports";
import { SessionDetail } from "./SessionDetail";

/** Sessions on one page. */
const PAGE = 12;

/** How far the estimate may be from Claude Code's figure before prices may be out of date. */
const DRIFT_LIMIT = 0.02;

export function Sessions() {
  const { view } = useView();
  if (view.session !== null) return <SessionDetail id={view.session} />;
  return <SessionList />;
}

function SessionList() {
  const { view, change } = useView();
  const days = useDays();
  const filters = useFilters();
  const range = useRange();
  const search = view.search === "" ? null : view.search;
  const order = view.sessionOrder;
  const params = { days, filters, search, order, offset: view.offset, limit: PAGE };
  const answer = useRequest("sessions", params);
  const kept = useKept(params, answer);
  const page = kept?.data;
  const offset = kept?.params.offset ?? 0;
  const provenance = useProvenance(page?.totals);
  const agents = useAgents();
  // With several agents in view, each row says whose session it is; Claude Code's own figure
  // applies to Claude Code's sessions only.
  const both = agents.length > 1;
  const claude = agents.includes("claude-code");
  const prompts = (page?.rows ?? []).reduce((sum, row) => sum + row.totals.perPromptRequests, 0);
  const summary =
    page &&
    `${grouped(page.total)} ${
      kept.params.search === null
        ? `${page.total === 1 ? "session" : "sessions"} ${range.phrase}`
        : page.total === 1
          ? "session matches"
          : "sessions match"
    } · ${money(page.totals.cost.total)} ${COST_WORDS[provenance]}`;
  const narrowed =
    search !== null || filters.agent !== null || filters.project !== null || filters.model !== null;
  const total = page?.total ?? 0;
  const exportScope = useExportScope(
    total,
    "session",
    "sessions",
    total > PAGE ? "that match, not only this page" : total === 1 ? "that matches" : "that match",
  );
  const heading = {
    order,
    onSort: (sessionOrder: typeof order) => {
      change({ sessionOrder });
    },
  };
  return (
    <div className="section">
      <SectionHead title="Sessions" summary={summary}>
        <SearchField
          label="Search sessions"
          placeholder="Search titles and projects"
          value={view.search}
          onChange={(search) => {
            change({ search });
          }}
        />
        <RangeMenu />
        <AgentMenu />
        <ProjectMenu />
        <ModelMenu />
        <ExportMenu
          what={{
            dataset: "sessions",
            days,
            filters,
            search,
            order,
          }}
          scope={exportScope}
          className="button export-button"
        />
      </SectionHead>
      <section aria-label="Sessions" aria-busy={answer.data === undefined} className="panel list">
        <TableScroll label="Sessions">
          <table className="data sessions">
            <thead>
              <tr>
                <th scope="col">Session</th>
                {both && (
                  <th scope="col" className="left">
                    Agent
                  </th>
                )}
                <SortHeading figure="started" {...heading}>
                  Started
                </SortHeading>
                <SortHeading figure="duration" {...heading}>
                  Duration
                </SortHeading>
                <th scope="col" className="left">
                  Models
                </th>
                <SortHeading figure="requests" {...heading}>
                  Requests
                </SortHeading>
                <SortHeading figure="subagents" {...heading}>
                  Subagents
                </SortHeading>
                <SortHeading figure="tokens" {...heading}>
                  Tokens
                </SortHeading>
                <SortHeading figure="cost" {...heading}>
                  <CostHeading provenance={provenance} />
                </SortHeading>
                {claude && (
                  <th scope="col" className="left">
                    Claude Code's own figure
                  </th>
                )}
              </tr>
            </thead>
            <tbody>
              {page?.rows.map((row) => (
                <Row key={row.id} row={row} agent={both} ownFigure={claude} />
              ))}
            </tbody>
          </table>
        </TableScroll>
        {page?.total === 0 && (
          <div className="empty-list">
            <p className="note">
              {narrowed ? "No session in these days matches." : "No sessions in these days."}
            </p>
            {narrowed && (
              <button
                type="button"
                className="button small raised"
                onClick={() => {
                  change({ search: "", agent: null, project: null, model: null });
                }}
              >
                Clear the search and filters
              </button>
            )}
          </div>
        )}
        {page && page.total > 0 && (
          <div className="pages">
            <span>
              Showing {grouped(offset + 1)} to{" "}
              {grouped(Math.min(page.total, offset + page.rows.length))} of {grouped(page.total)}{" "}
              {page.total === 1 ? "session" : "sessions"}
            </span>
            <div className="actions">
              <button
                type="button"
                className="button small quiet"
                disabled={view.offset === 0}
                onClick={() => {
                  change({ offset: Math.max(0, view.offset - PAGE) });
                }}
              >
                Previous
              </button>
              <button
                type="button"
                className="button small raised"
                disabled={view.offset + PAGE >= page.total}
                onClick={() => {
                  change({ offset: view.offset + PAGE });
                }}
              >
                Next
              </button>
            </div>
          </div>
        )}
      </section>
      {claude && (
        <p className="footnote">
          "Claude Code's own figure" compares our estimate with the session cost Claude Code records
          itself, which it writes as each of its processes ends. A figure that counts other requests
          than the history holds is not compared.
          {both &&
            " Copilot's sessions cost what Copilot recorded, so there is nothing to compare."}
        </p>
      )}
      {prompts > 0 && <p className="footnote">{promptsNote(prompts)}</p>}
    </div>
  );
}

function Row({
  row,
  agent,
  ownFigure,
}: {
  row: SessionRow;
  /** Shows whose session it is, which also tells whether its cost is an estimate or recorded. */
  agent: boolean;
  /** Shows how the estimate compares with Claude Code's own figure. */
  ownFigure: boolean;
}) {
  const status = useStatus();
  const { change } = useView();
  const now = useNow(60_000);
  const series = useSeries();
  const running = isRunning(row, now);
  const open = (event: MouseEvent) => {
    event.preventDefault();
    change({ session: row.id });
    toTop();
  };
  const priced = row.models.filter((model) => !unpriced(model));
  const unpricedCount = row.models.length - priced.length;
  return (
    <tr>
      <th scope="row" className="session-cell">
        <a href={`#session-${row.id}`} onClick={open} className="session-link">
          <span className="session-title">
            <span className="title-text">{row.title ?? "Untitled session"}</span>
            {running && <Pill tone="accent">Running</Pill>}
          </span>
          <span className="mono session-project">
            <span className="nowrap">{row.project.name}</span>
            {row.worktree && (
              <>
                {" · "}
                <span className="nowrap">{row.worktree.name}</span>
              </>
            )}
          </span>
        </a>
      </th>
      {agent && <td className="left nowrap">{agentName(row.agent)}</td>}
      <td className="nowrap">{dayAndTime(row.firstMs, now, status.timeZone)}</td>
      <td className="nowrap">{duration(row.lastMs - row.firstMs)}</td>
      <td className="left">
        <span
          className="model-swatches"
          role="img"
          aria-label={`${priced.map((model) => model.name).join(", ")}${
            unpricedCount > 0
              ? `${priced.length > 0 ? ", and " : ""}${unpricedCount === 1 ? "one unpriced model" : `${String(unpricedCount)} unpriced models`}`
              : ""
          }`}
        >
          {priced.map((model) => (
            <span
              key={model.id}
              className="swatch"
              style={{ background: seriesFill(series.get(model.id) ?? "other") }}
            />
          ))}
        </span>
      </td>
      <td>{grouped(row.totals.requests)}</td>
      <td>{grouped(row.subagents)}</td>
      <td>{compact(tokensOf(row.totals))}</td>
      <td className="strong nowrap">{costText(row.totals)}</td>
      {ownFigure && (
        <td className="left own-figure">
          {row.agent === "claude-code" ? (
            <OwnFigure
              reported={row.reportedUsd}
              drift={row.drift}
              running={running}
              unpricedModels={unpricedCount}
            />
          ) : (
            <span className="figure-check muted">Recorded cost</span>
          )}
        </td>
      )}
    </tr>
  );
}

/** A model the price table does not list: the server names it by its id. */
export function unpriced(model: Model): boolean {
  return model.name === model.id;
}

/** How the estimate compares with the cost Claude Code recorded for the session. */
export function OwnFigure({
  reported,
  drift,
  running,
  unpricedModels,
  long = false,
}: {
  reported: number | null | undefined;
  /** How far the estimate is from Claude Code's figure for the same requests, when it counts
   * them. */
  drift: number | null | undefined;
  running: boolean;
  unpricedModels: number;
  /** Says `Matches within 0.1%` rather than `Within 0.1%`. */
  long?: boolean;
}) {
  if (unpricedModels > 0) {
    return (
      <span className="figure-check strong-text">
        <Warning size={14} className="warning-mark" />
        {unpricedModels === 1 ? "1 model unpriced" : `${String(unpricedModels)} models unpriced`}
      </span>
    );
  }
  if (running) {
    return <span className="figure-check muted">Not ended yet</span>;
  }
  if (reported === null || reported === undefined || reported <= 0) {
    return <span className="figure-check muted">None recorded</span>;
  }
  if (drift === null || drift === undefined) {
    return (
      <span className="figure-check muted">
        {long ? "Counts other requests, so not compared" : "Not comparable"}
      </span>
    );
  }
  if (Math.abs(drift) <= DRIFT_LIMIT) {
    const within = Math.max(0.1, Math.abs(drift) * 100).toFixed(1);
    return (
      <span className="figure-check">
        <Check size={14} />
        {long ? `Matches within ${within}%` : `Within ${within}%`}
      </span>
    );
  }
  return (
    <span className="figure-check strong-text">
      <Warning size={14} className="warning-mark" />
      {String(Math.round(Math.abs(drift) * 100))}% {drift < 0 ? "lower" : "higher"}, prices may be
      out of date
    </span>
  );
}
