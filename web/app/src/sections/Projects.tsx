// Projects: each project's cost per day, sessions, requests, tokens and share of the cost, for the
// chosen days and model; each agent's projects apart while the view covers several. A search finds
// projects by name, folder or git worktree, any figure sorts them, and the small ones open from a
// row that adds them up.

import { Fragment, type ReactNode } from "react";

import type { ProjectRow } from "@agent-dashboard/protocol";

import { type AgentOverview, agentFill, agentName } from "../agents";
import { Sparkline } from "../charts/small";
import { useStatus } from "../context";
import { useRequest } from "../data";
import { compact, dayAndTime, grouped, money, percent } from "../format";
import { type Added, added, BY_COST, matching, ordered, split } from "../projects";
import { SearchField, SortHeading } from "../ui/controls";
import { ChevronDown } from "../ui/icons";
import { TableScroll } from "../ui/panels";
import { useNow } from "../ui/time";
import { useView } from "../view";
import {
  AgentMenu,
  COST_WORDS,
  CostHeading,
  ModelMenu,
  promptsNote,
  RangeMenu,
  SectionHead,
  shortPath,
  useAgents,
  useByAgent,
  useDays,
  useExportScope,
  useFilters,
  useOpenProject,
  useProvenance,
  useRange,
} from "./common";
import { ExportMenu } from "../exports";
import { costPerDay } from "./series";

/** One agent's projects, or every project while the view covers one agent. */
interface Part {
  /** Whose projects they are, by which their small ones are remembered as open. */
  agent: string;
  /** The agent's own figures, while the view covers several. */
  group: AgentOverview | undefined;
  /** The projects that match, added up. */
  sum: Added;
  /** The cost their shares are of. */
  total: number;
  shown: readonly ProjectRow[];
  small: readonly ProjectRow[];
  /** The highest cost on a row, which has the longest bar. */
  largest: number;
}

export function Projects() {
  const { view, change } = useView();
  const days = useDays();
  const filters = useFilters();
  const range = useRange();
  const agents = useAgents();
  const search = view.projectSearch;
  const order = view.projectOrder;
  const overview = useRequest("overview", { days, filters: { ...filters, project: null } }).data;
  const byAgent = useByAgent(days, { ...filters, project: null });
  const rows = overview ? matching(overview.projects, search) : [];
  const total = overview?.totals.cost.total ?? 0;
  // The small projects are together only in the list's own order: in any other, or in what a
  // search finds, each has its place.
  const together =
    search === "" && order.by === BY_COST.by && order.ascending === BY_COST.ascending;
  // Each agent is paid for apart, so its projects' shares, bars and small projects are of its own
  // cost; its own row gives its share of the whole.
  const parts: Part[] = (
    byAgent
      ? byAgent.map((group) => ({
          agent: group.agent,
          group,
          total: group.overview.totals.cost.total,
          rows: matching(group.overview.projects, search),
        }))
      : [{ agent: agents[0] ?? "", group: undefined, total, rows }]
  )
    .filter((part) => part.rows.length > 0)
    .map(({ rows, ...part }) => {
      const list = ordered(rows, order);
      const { shown, small } = together ? split(list, part.total) : { shown: list, small: [] };
      return {
        ...part,
        sum: added(rows),
        shown,
        small,
        largest: Math.max(...shown.map((row) => row.totals.cost.total), added(small).cost),
      };
    });
  const small = parts.flatMap((part) => part.small);
  const prompts = overview?.totals.perPromptRequests ?? 0;
  const provenance = useProvenance(overview?.totals);
  const cost = `${money(search === "" ? total : added(rows).cost)} ${COST_WORDS[provenance]}`;
  const summary = !overview
    ? undefined
    : search === ""
      ? `${grouped(rows.length)} ${rows.length === 1 ? "project" : "projects"} ${range.phrase} · ${cost}`
      : `${grouped(rows.length)} ${rows.length === 1 ? "project matches" : "projects match"} · ${cost}`;
  const exportScope = useExportScope(
    rows.length,
    "project",
    "projects",
    search === "" ? undefined : rows.length === 1 ? "that matches" : "that match",
  );
  const heading = {
    order,
    onSort: (projectOrder: typeof order) => {
      change({ projectOrder });
    },
  };
  return (
    <div className="section">
      <SectionHead title="Projects" summary={summary}>
        <SearchField
          label="Search projects"
          placeholder="Search projects"
          value={search}
          onChange={(projectSearch) => {
            change({ projectSearch });
          }}
        />
        <RangeMenu />
        <AgentMenu />
        <ModelMenu />
        <ExportMenu
          what={{
            dataset: "projects",
            days,
            filters: { ...filters, project: null },
            search: search === "" ? null : search,
          }}
          scope={exportScope}
          className="button export-button"
        />
      </SectionHead>
      <section aria-label="Projects" className="panel list">
        <TableScroll label="Projects">
          <table className="data projects">
            <thead>
              <tr>
                <SortHeading figure="name" names {...heading}>
                  Project
                </SortHeading>
                <th scope="col" className="left">
                  {overview && overview.days.first !== overview.days.last
                    ? `Daily cost, ${grouped(daysIn(overview.days.first, overview.days.last))} days`
                    : "Daily cost"}
                </th>
                <SortHeading figure="active" {...heading}>
                  Last active
                </SortHeading>
                <SortHeading figure="sessions" {...heading}>
                  Sessions
                </SortHeading>
                <SortHeading figure="requests" {...heading}>
                  Requests
                </SortHeading>
                <SortHeading figure="tokens" {...heading}>
                  Tokens
                </SortHeading>
                <SortHeading figure="cost" {...heading}>
                  <CostHeading provenance={provenance} />
                </SortHeading>
                <th scope="col" className="left share-column-narrow">
                  Share
                </th>
              </tr>
            </thead>
            {overview &&
              parts.map((part) => (
                <Rows
                  key={part.agent}
                  part={part}
                  first={overview.days.first}
                  last={overview.days.last}
                  total={total}
                />
              ))}
          </table>
        </TableScroll>
        {overview && rows.length === 0 && (
          <div className="empty-list">
            <p className="note">
              {search === "" ? "No projects in these days." : "No project matches the search."}
            </p>
            {search !== "" && (
              <button
                type="button"
                className="button small raised"
                onClick={() => {
                  change({ projectSearch: "" });
                }}
              >
                Clear the search
              </button>
            )}
          </div>
        )}
      </section>
      <p className="footnote">
        A project is the folder a session ran in; a git worktree counts with its repository.
        {small.length > 0 &&
          ` "Other projects" adds up ${
            byAgent
              ? "an agent's projects with less than 2% of its cost each"
              : `the ${grouped(small.length)} projects with less than 2% of the cost each`
          }; open it to see them.`}
        {prompts > 0 && ` ${promptsNote(prompts)}`}
      </p>
    </div>
  );
}

/** An agent's row where the view covers several, its projects', and its small projects', which
 * their row opens. */
function Rows({
  part,
  first,
  last,
  total,
}: {
  part: Part;
  first: string;
  last: string;
  /** The cost of every agent's projects. */
  total: number;
}) {
  const { view, change } = useView();
  const { agent, group, small } = part;
  const open = view.opened.includes(agent);
  const project = (row: ProjectRow, depth: number) => (
    <Project
      key={row.project.id}
      row={row}
      first={first}
      last={last}
      total={part.total}
      largest={part.largest}
      depth={depth}
      agent={group ? agent : view.agent}
    />
  );
  const depth = group ? 1 : 0;
  return (
    <tbody className={group ? "agent-group" : undefined}>
      {group && (
        <Figures
          className="agent-row"
          scope="rowgroup"
          name={agentName(agent)}
          sum={part.sum}
          first={first}
          last={last}
          total={total}
        >
          <span className="swatch-name">
            <span className="swatch" style={{ background: agentFill(agent) }} />
            <span className="project-title">{agentName(agent)}</span>
          </span>
        </Figures>
      )}
      {part.shown.map((row) => project(row, depth))}
      {small.length > 0 && (
        <Figures
          name="the other projects"
          sum={added(small)}
          first={first}
          last={last}
          total={part.total}
          largest={part.largest}
        >
          <button
            type="button"
            aria-expanded={open}
            className={`project-link others depth-${String(depth)}`}
            onClick={() => {
              change({
                opened: open
                  ? view.opened.filter((other) => other !== agent)
                  : [...view.opened, agent],
              });
            }}
          >
            <span className="others-title">
              <span className="project-title">Other projects</span>
              <ChevronDown size={13} />
            </span>
            <span className="mono project-path">{grouped(small.length)} projects</span>
          </button>
        </Figures>
      )}
      {open && small.map((row) => project(row, depth + 1))}
    </tbody>
  );
}

function Project({
  row,
  first,
  last,
  total,
  largest,
  depth,
  agent,
}: {
  row: ProjectRow;
  first: string;
  last: string;
  total: number;
  largest: number;
  /** How many rows it is under: its agent's, and the other projects'. */
  depth: number;
  /** The agent whose sessions it opens, or `null` for every agent's. */
  agent: string | null;
}) {
  const openProject = useOpenProject();
  return (
    <Figures
      name={row.project.name}
      sum={added([row])}
      first={first}
      last={last}
      total={total}
      largest={largest}
    >
      <a
        href={`#project-${row.project.id}`}
        onClick={openProject(row.project.id, agent)}
        className={`project-link depth-${String(depth)}`}
      >
        <span className="mono project-title">{row.project.name}</span>
        <Folders row={row} />
      </a>
    </Figures>
  );
}

/** A path that breaks after a separator where its column has no room for all of it. */
function Path({ children }: { children: string }) {
  return (children.match(/[^\\/]+[\\/]*|[\\/]+/g) ?? []).map((part, index) => (
    <Fragment key={index}>
      {index > 0 && <wbr />}
      {part}
    </Fragment>
  ));
}

/** A project's working folder, and how many git worktrees its sessions ran in. */
function Folders({ row }: { row: ProjectRow }) {
  const { path } = row.project;
  const count = row.worktrees.length;
  if (!path && count === 0) return null;
  return (
    <span className="mono project-path">
      {path && <Path>{shortPath(path)}</Path>}
      {path && count > 0 && " · "}
      {count > 0 && (
        <span className="nowrap">
          {grouped(count)} {count === 1 ? "worktree" : "worktrees"}
        </span>
      )}
    </span>
  );
}

/** A row of figures: a project's, several projects' added up, or an agent's. */
function Figures({
  children,
  name,
  sum,
  first,
  last,
  total,
  largest,
  scope = "row",
  className,
}: {
  /** What the row is of, in its first cell. */
  children: ReactNode;
  /** What the row is of, in words. */
  name: string;
  sum: Added;
  first: string;
  last: string;
  /** The cost its share is of. */
  total: number;
  /** The cost with the longest bar; without it, the share has no bar. */
  largest?: number;
  scope?: "row" | "rowgroup";
  className?: string;
}) {
  const status = useStatus();
  const now = useNow(60_000);
  const costs = costPerDay(sum.daily, first, last);
  const share = (
    <span className="share-text ink-2">{percent(total > 0 ? (sum.cost / total) * 100 : 0)}</span>
  );
  return (
    <tr className={className}>
      <th scope={scope}>{children}</th>
      <td className="left">
        <Sparkline
          values={costs}
          width={140}
          height={28}
          stroke="var(--bar)"
          label={`Daily cost for ${name} over ${grouped(costs.length)} days`}
          format={money}
        />
      </td>
      <td className="nowrap">{dayAndTime(sum.lastMs, now, status.timeZone)}</td>
      <td>{grouped(sum.sessions)}</td>
      <td>{grouped(sum.requests)}</td>
      <td>{compact(sum.tokens)}</td>
      <td className="strong nowrap">
        {sum.requests > 0 && sum.unpriced === sum.requests
          ? "Unpriced"
          : `${money(sum.cost)}${sum.unpriced > 0 ? " + unpriced" : ""}`}
      </td>
      <td className="left">
        {largest === undefined ? (
          share
        ) : (
          <span className="share-cell">
            <span
              className="bar"
              aria-hidden="true"
              // The longest bar leaves room for its percentage.
              style={{
                width: `calc((100% - 44px) * ${String(largest > 0 ? sum.cost / largest : 0)})`,
              }}
            />
            {share}
          </span>
        )}
      </td>
    </tr>
  );
}

function daysIn(first: string, last: string): number {
  return Math.round((Date.parse(last) - Date.parse(first)) / 86_400_000) + 1;
}
