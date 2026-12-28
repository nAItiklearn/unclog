import { useState } from "react";
import type { HandoffBrief, SessionHit, SessionIndexReport } from "../types";

interface SessionHandoffTabProps {
  indexReport: SessionIndexReport | null;
  hits: SessionHit[];
  brief: HandoffBrief | null;
  busy: boolean;
  query: string;
  onQueryChange: (value: string) => void;
  onRebuild: () => Promise<void>;
  onSearch: () => Promise<void>;
  onHandoff: () => Promise<void>;
  sourceTool: string;
  selectedSession: string;
  tokenBudget: number;
  openedSession: string | null;
  onSourceToolChange: (value: string) => void;
  onSelectedSessionChange: (value: string) => void;
  onTokenBudgetChange: (value: number) => void;
  onOpenSession: (id: string) => Promise<void>;
  onExportSession: (id: string) => Promise<void>;
}

export function SessionHandoffTab({
  indexReport,
  hits,
  brief,
  busy,
  query,
  onQueryChange,
  onRebuild,
  onSearch,
  onHandoff,
  sourceTool,
  selectedSession,
  tokenBudget,
  openedSession,
  onSourceToolChange,
  onSelectedSessionChange,
  onTokenBudgetChange,
  onOpenSession,
  onExportSession,
}: SessionHandoffTabProps) {
  const [copied, setCopied] = useState(false);

  async function copyBrief() {
    if (!brief) return;
    await navigator.clipboard.writeText(brief.markdown);
    setCopied(true);
  }

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-ink">Cross Agent Handoff and Session Search</h1>
        <p className="mt-1 text-sm text-mute">
          Indexes local transcripts incrementally and builds a scrubbed handoff brief from the
          selected session. Nothing is uploaded.
        </p>
      </div>

      <div className="flex flex-wrap items-end gap-3">
        <button
          type="button"
          onClick={() => void onRebuild()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          {busy ? "Working" : "Update local index"}
        </button>
        <label className="flex flex-col gap-1 text-sm text-mute">
          Source tool
          <input
            type="text"
            value={sourceTool}
            onChange={(e) => onSourceToolChange(e.target.value)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink"
            placeholder="OpenAI Codex"
          />
        </label>
        <label className="flex flex-col gap-1 text-sm text-mute">
          Token budget
          <input
            type="number"
            value={tokenBudget}
            onChange={(e) => onTokenBudgetChange(Number(e.target.value) || 1200)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink"
          />
        </label>
        <button
          type="button"
          onClick={() => void onHandoff()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Generate handoff brief
        </button>
      </div>

      {indexReport && (
        <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
          Indexed {indexReport.indexed} sessions into {indexReport.db_path}.
          {indexReport.warnings.length > 0 ? ` ${indexReport.warnings[0]}` : ""}
        </div>
      )}

      <div className="flex flex-wrap items-end gap-3">
        <label className="flex min-w-[280px] flex-1 flex-col gap-1 text-sm text-mute">
          Search sessions
          <input
            type="text"
            value={query}
            onChange={(e) => onQueryChange(e.target.value)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
            placeholder="error, function, or file name"
          />
        </label>
        <button
          type="button"
          onClick={() => void onSearch()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Search
        </button>
      </div>

      {hits.length === 0 ? (
        <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
          No session hits yet. Rebuild the index, then search.
        </div>
      ) : (
        <div className="space-y-2">
          {hits.map((hit) => (
            <div key={hit.id} className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-sm text-ink">
                {hit.tool} · {hit.title}
              </div>
              <div className="text-xs text-faint">{hit.path}</div>
              <div className="mt-1 text-sm text-mute">{hit.snippet}</div>
              <div className="mt-2 flex gap-2">
                <button
                  type="button"
                  onClick={() => {
                    onSelectedSessionChange(hit.id);
                    void onOpenSession(hit.id);
                  }}
                  className="rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover"
                >
                  Open
                </button>
                <button
                  type="button"
                  onClick={() => void onExportSession(hit.id)}
                  className="rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover"
                >
                  Export
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      {selectedSession && (
        <div className="text-xs text-faint">Selected session: {selectedSession}</div>
      )}
      {openedSession && (
        <pre className="max-h-60 overflow-auto whitespace-pre-wrap rounded-md border border-line bg-panel px-3.5 py-3 text-xs text-mute">
          {openedSession}
        </pre>
      )}

      {brief && (
        <div className="rounded-md border border-line bg-panel px-3.5 py-3">
          <div className="flex items-center justify-between gap-3">
            <div className="text-sm text-ink">
              {brief.source_tool} · {brief.estimated_tokens} tokens
            </div>
            <button
              type="button"
              onClick={() => void copyBrief()}
              className="rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover"
            >
              {copied ? "Copied" : "Copy brief"}
            </button>
          </div>
          <pre className="mt-3 max-h-80 overflow-auto whitespace-pre-wrap text-xs text-mute">
            {brief.markdown}
          </pre>
        </div>
      )}
    </div>
  );
}
