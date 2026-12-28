import type { WorktreeInfo } from "../types";

interface WorktreeStudioTabProps {
  worktrees: WorktreeInfo[];
  preview: string | null;
  overlap: string | null;
  busy: boolean;
  name: string;
  onNameChange: (name: string) => void;
  onRefresh: () => Promise<void>;
  onPreviewCreate: () => Promise<void>;
  onCreate: () => Promise<void>;
}

export function WorktreeStudioTab({
  worktrees,
  preview,
  overlap,
  busy,
  name,
  onNameChange,
  onRefresh,
  onPreviewCreate,
  onCreate,
}: WorktreeStudioTabProps) {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-ink">Parallel Agent Worktree Studio</h1>
        <p className="mt-1 text-sm text-mute">
          Lists real Git worktrees. Creating a new worktree on this repo waits for confirmation after
          preview.
        </p>
      </div>
      {overlap && (
        <div className="rounded-md border border-line bg-review-soft px-3.5 py-3 text-sm text-review">
          {overlap}
        </div>
      )}
      <label className="flex max-w-sm flex-col gap-1 text-sm text-mute">
        Worktree name
        <input
          type="text"
          value={name}
          onChange={(e) => onNameChange(e.target.value)}
          className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
        />
      </label>
      <div className="flex gap-2">
        <button
          type="button"
          onClick={() => void onRefresh()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Refresh worktrees
        </button>
        <button
          type="button"
          onClick={() => void onPreviewCreate()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Preview new worktree
        </button>
        <button
          type="button"
          onClick={() => void onCreate()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Create worktree
        </button>
      </div>
      {worktrees.length === 0 ? (
        <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
          No worktrees loaded yet.
        </div>
      ) : (
        worktrees.map((item) => (
          <div key={item.path} className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm">
            <div className="text-ink">{item.branch || "detached"}</div>
            <div className="text-mute">{item.path}</div>
            <div className="text-xs text-faint">
              {item.dirty_files} dirty files · {item.ahead} ahead · {item.behind} behind
            </div>
          </div>
        ))
      )}
      {preview && (
        <div className="rounded-md border border-line bg-review-soft px-3.5 py-3 text-sm text-review">
          {preview}
        </div>
      )}
    </div>
  );
}
