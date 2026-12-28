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
          Indexes local transcripts on D: and builds a scrubbed handoff brief from the latest real
          session. Nothing is uploaded.
        </p>
      </div>

      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          onClick={() => void onRebuild()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          {busy ? "Working" : "Rebuild local index"}
        </button>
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
            </div>
          ))}
        </div>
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
