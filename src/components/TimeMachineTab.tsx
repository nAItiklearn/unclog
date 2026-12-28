import type { SnapshotInfo } from "../types";

interface TimeMachineTabProps {
  snapshots: SnapshotInfo[];
  preview: string[];
  busy: boolean;
  onCreate: () => Promise<void>;
  onRefresh: () => Promise<void>;
  onPreviewRestore: (id: string) => Promise<void>;
  onRestore: (id: string) => Promise<void>;
}

export function TimeMachineTab({
  snapshots,
  preview,
  busy,
  onCreate,
  onRefresh,
  onPreviewRestore,
  onRestore,
}: TimeMachineTabProps) {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-ink">Agent Time Machine</h1>
        <p className="mt-1 text-sm text-mute">
          Snapshots stay in the Unclog data folder. Restore shows a preview first and rewrites the
          project only after you confirm. Restore also snapshots the current project first.
        </p>
      </div>
      <div className="flex gap-2">
        <button
          type="button"
          onClick={() => void onCreate()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Create snapshot
        </button>
        <button
          type="button"
          onClick={() => void onRefresh()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Refresh list
        </button>
      </div>
      {snapshots.length === 0 ? (
        <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
          No snapshots yet.
        </div>
      ) : (
        snapshots.map((snap) => (
          <div
            key={snap.id}
            className="flex items-center justify-between rounded-md border border-line bg-panel px-3.5 py-3"
          >
            <div className="text-sm text-ink">
              {snap.id} · {snap.file_count} files · {snap.bytes} bytes
            </div>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => void onPreviewRestore(snap.id)}
                className="rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover"
              >
                Preview restore
              </button>
              <button
                type="button"
                onClick={() => void onRestore(snap.id)}
                disabled={preview.length === 0}
                className="rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover disabled:text-faint"
              >
                Restore snapshot
              </button>
            </div>
          </div>
        ))
      )}
      {preview.map((line) => (
        <div key={line} className="text-sm text-mute">
          {line}
        </div>
      ))}
    </div>
  );
}
