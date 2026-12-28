import type { WorktreeInfo } from "../types";

interface WorktreeStudioTabProps {
  worktrees: WorktreeInfo[];
  preview: string | null;
  overlap: string | null;
  busy: boolean;
  name: string;
  baseBranch: string;
  copyFiles: string;
  launchTool: string;
  onNameChange: (name: string) => void;
  onBaseBranchChange: (value: string) => void;
  onCopyFilesChange: (value: string) => void;
  onLaunchToolChange: (value: string) => void;
  onRefresh: () => Promise<void>;
  onPreviewCreate: () => Promise<void>;
  onCreate: () => Promise<void>;
  onPreviewMerge: () => Promise<void>;
  onMerge: () => Promise<void>;
  onPreviewDiscard: () => Promise<void>;
  onDiscard: () => Promise<void>;
  onLaunch: (path: string) => Promise<void>;
}

export function WorktreeStudioTab({
  worktrees,
  preview,
  overlap,
  busy,
  name,
  baseBranch,
  copyFiles,
  launchTool,
  onNameChange,
  onBaseBranchChange,
  onCopyFilesChange,
  onLaunchToolChange,
  onRefresh,
  onPreviewCreate,
  onCreate,
  onPreviewMerge,
  onMerge,
  onPreviewDiscard,
  onDiscard,
  onLaunch,
}: WorktreeStudioTabProps) {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-ink">Parallel Agent Worktree Studio</h1>
        <p className="mt-1 text-sm text-mute">
          Lists real Git worktrees. Create, merge, and discard wait for a preview and confirmation.
          A merge conflict aborts and leaves both worktrees untouched.
        </p>
      </div>
      {overlap && (
        <div className="rounded-md border border-line bg-review-soft px-3.5 py-3 text-sm text-review">
          {overlap}
        </div>
      )}
      <div className="flex flex-wrap gap-3">
        <label className="flex max-w-sm flex-col gap-1 text-sm text-mute">
          Worktree name
          <input
            type="text"
            value={name}
            onChange={(e) => onNameChange(e.target.value)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
          />
        </label>
        <label className="flex max-w-sm flex-col gap-1 text-sm text-mute">
          Base branch
          <input
            type="text"
            value={baseBranch}
            onChange={(e) => onBaseBranchChange(e.target.value)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
          />
        </label>
        <label className="flex min-w-[220px] flex-1 flex-col gap-1 text-sm text-mute">
          Local files to copy
          <input
            type="text"
            value={copyFiles}
            onChange={(e) => onCopyFilesChange(e.target.value)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
          />
        </label>
        <label className="flex max-w-sm flex-col gap-1 text-sm text-mute">
          Launch tool
          <select
            value={launchTool}
            onChange={(e) => onLaunchToolChange(e.target.value)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
          >
            <option value="cursor">Cursor</option>
            <option value="codex">Codex</option>
            <option value="claude">Claude</option>
            <option value="opencode">OpenCode</option>
          </select>
        </label>
      </div>
      <div className="flex flex-wrap gap-2">
        <button type="button" onClick={() => void onRefresh()} disabled={busy} className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint">
          Refresh worktrees
        </button>
        <button type="button" onClick={() => void onPreviewCreate()} disabled={busy} className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint">
          Preview new worktree
        </button>
        <button type="button" onClick={() => void onCreate()} disabled={busy} className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint">
          Create worktree
        </button>
        <button type="button" onClick={() => void onPreviewMerge()} disabled={busy} className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint">
          Preview merge
        </button>
        <button type="button" onClick={() => void onMerge()} disabled={busy} className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint">
          Merge back
        </button>
        <button type="button" onClick={() => void onPreviewDiscard()} disabled={busy} className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint">
          Preview discard
        </button>
        <button type="button" onClick={() => void onDiscard()} disabled={busy} className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint">
          Discard worktree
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
            <button
              type="button"
              onClick={() => void onLaunch(item.path)}
              className="mt-2 rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover"
            >
              Launch {launchTool}
            </button>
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
