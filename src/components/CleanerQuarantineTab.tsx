import type { CleanupResult, DetectedItem, QuarantineEntry } from "../types";
import { daysUntil, formatBytes, formatGb } from "../lib/format";

interface CleanerQuarantineTabProps {
  selectedItems: DetectedItem[];
  quarantineEntries: QuarantineEntry[];
  lastCleanupResult: CleanupResult | null;
  reclaimedSessionBytes: number;
  restoringId: string | null;
  onOpenDryRun: () => void;
  onRestoreEntry: (id: string) => Promise<void>;
}

export function CleanerQuarantineTab({
  selectedItems,
  quarantineEntries,
  lastCleanupResult,
  reclaimedSessionBytes,
  restoringId,
  onOpenDryRun,
  onRestoreEntry,
}: CleanerQuarantineTabProps) {
  const greenItems = selectedItems.filter((i) => i.tier === "green");
  const amberItems = selectedItems.filter((i) => i.tier === "amber");
  const greenBytes = greenItems.reduce((s, i) => s + i.size_bytes, 0);
  const amberBytes = amberItems.reduce((s, i) => s + i.size_bytes, 0);
  const activeQuarantine = quarantineEntries.filter((e) => !e.restored);

  return (
    <div className="space-y-6">
      <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
        <div className="rounded-md border border-line bg-panel p-4">
          <div className="text-xs text-mute">Reclaimed this session</div>
          <div className="mt-2 text-2xl font-semibold tabular-nums text-safe">
            {formatGb(reclaimedSessionBytes)}
          </div>
          <div className="mt-1 text-xs text-mute">Safe caches are deleted directly, not sent to Recycle Bin.</div>
        </div>

        <div className="rounded-md border border-line bg-panel p-4">
          <div className="text-xs text-mute">Direct delete</div>
          <div className="mt-2 text-2xl font-semibold tabular-nums text-ink">
            {formatBytes(greenBytes)}
          </div>
          <div className="mt-1 text-xs text-mute">{greenItems.length} regenerable targets queued</div>
        </div>

        <div className="rounded-md border border-line bg-panel p-4">
          <div className="text-xs text-mute">14-day quarantine</div>
          <div className="mt-2 text-2xl font-semibold tabular-nums text-review">
            {formatBytes(amberBytes)}
          </div>
          <div className="mt-1 text-xs text-mute">
            {amberItems.length} review targets, about 85% saved immediately
          </div>
        </div>
      </div>

      <section className="rounded-md border border-line bg-panel">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-4 py-2.5 text-sm">
          <span className="font-semibold text-ink">Queued targets ({selectedItems.length})</span>
          <button
            type="button"
            disabled={selectedItems.length === 0}
            onClick={onOpenDryRun}
            className="rounded-md bg-accent px-3 py-1 font-medium text-accent-ink hover:opacity-90 disabled:cursor-not-allowed disabled:bg-muted disabled:text-faint"
          >
            Preview cleanup
          </button>
        </div>

        <div className="divide-y divide-line">
          {selectedItems.length === 0 ? (
            <div className="px-4 py-6 text-sm text-mute">
              Select safe or review items in AI Agents & Radar to stage them here.
            </div>
          ) : (
            selectedItems.map((item) => (
              <div
                key={item.id}
                className="flex items-center justify-between gap-4 px-4 py-2.5 text-sm"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-semibold text-ink">{item.app_name}</span>
                    <span
                      className={`rounded px-1.5 py-0.5 text-xs ${
                        item.tier === "green" ? "bg-safe-soft text-safe" : "bg-review-soft text-review"
                      }`}
                    >
                      {item.tier === "green" ? "Direct delete" : "Quarantine 14 days"}
                    </span>
                  </div>
                  <div className="mt-0.5 truncate font-mono text-xs text-faint">{item.path}</div>
                </div>
                <span className="shrink-0 font-semibold tabular-nums text-ink">
                  {formatBytes(item.size_bytes)}
                </span>
              </div>
            ))
          )}
        </div>

        {lastCleanupResult && (
          <div className="border-t border-line bg-muted px-4 py-2.5 text-sm text-mute">
            <span>
              Last {lastCleanupResult.dry_run ? "preview" : "cleanup"}:{" "}
              <strong className="text-safe">{formatBytes(lastCleanupResult.total_reclaimed_bytes)}</strong>{" "}
              ({lastCleanupResult.files_affected.toLocaleString()} files)
            </span>
            {lastCleanupResult.errors.length > 0 && (
              <div className="mt-1 text-review">{lastCleanupResult.errors.join(" · ")}</div>
            )}
            {lastCleanupResult.outcomes
              .filter((outcome) => outcome.skipped_reason)
              .map((outcome) => (
                <div key={outcome.item_id} className="mt-1 text-review">
                  {outcome.path}: {outcome.skipped_reason}
                </div>
              ))}
          </div>
        )}
      </section>

      <section className="rounded-md border border-line bg-panel">
        <div className="flex items-center justify-between border-b border-line px-4 py-2.5 text-sm">
          <span className="font-semibold text-ink">14-day quarantine and undo</span>
          <span className="text-mute">{activeQuarantine.length} active</span>
        </div>

        <div className="divide-y divide-line">
          {quarantineEntries.length === 0 ? (
            <div className="px-4 py-6 text-sm text-mute">
              Quarantine is empty. Archived review items appear here with one-click undo.
            </div>
          ) : (
            quarantineEntries.map((entry) => {
              const remainingDays = daysUntil(entry.expires_at);
              const savedPct =
                entry.original_bytes > 0
                  ? Math.round((1 - entry.compressed_bytes / entry.original_bytes) * 100)
                  : 0;
              return (
                <div
                  key={entry.id}
                  className="flex flex-wrap items-center justify-between gap-4 px-4 py-3 text-sm"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-semibold text-ink">{entry.app_name}</span>
                      <span className="rounded bg-safe-soft px-1.5 py-0.5 text-xs text-safe">
                        {savedPct}% smaller
                      </span>
                      <span className="text-xs text-mute">{remainingDays} days left</span>
                    </div>
                    <div className="mt-1 truncate font-mono text-xs text-faint">{entry.original_path}</div>
                    <div className="mt-0.5 text-xs tabular-nums text-mute">
                      {formatBytes(entry.original_bytes)} → {formatBytes(entry.compressed_bytes)}
                    </div>
                  </div>

                  {entry.restored ? (
                    <span className="rounded bg-safe-soft px-2 py-1 text-xs text-safe">Restored</span>
                  ) : (
                    <button
                      type="button"
                      disabled={restoringId === entry.id}
                      onClick={() => onRestoreEntry(entry.id)}
                      className="rounded-md border border-line bg-canvas px-3 py-1 text-ink hover:bg-hover disabled:opacity-40"
                    >
                      {restoringId === entry.id ? "Restoring…" : "Restore to C:"}
                    </button>
                  )}
                </div>
              );
            })
          )}
        </div>
      </section>
    </div>
  );
}
