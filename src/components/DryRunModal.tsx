import { useState } from "react";
import type { CleanupResult, RelocationPlan } from "../types";
import { formatBytes } from "../lib/format";

interface DryRunCleanupModalProps {
  result: CleanupResult;
  hasAmber: boolean;
  executing: boolean;
  onClose: () => void;
  onConfirmExecute: (allowAmber: boolean) => Promise<void>;
}

export function DryRunCleanupModal({
  result,
  hasAmber,
  executing,
  onClose,
  onConfirmExecute,
}: DryRunCleanupModalProps) {
  const [confirmAmber, setConfirmAmber] = useState(!hasAmber);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="dry-run-cleanup-title"
    >
      <div className="w-full max-w-xl rounded-md border border-line bg-canvas text-sm">
        <div className="flex items-center justify-between border-b border-line bg-panel px-4 py-2.5">
          <h3 id="dry-run-cleanup-title" className="font-semibold text-ink">
            Cleanup preview
          </h3>
          <button type="button" onClick={onClose} className="text-mute hover:text-ink">
            Close
          </button>
        </div>

        <div className="space-y-4 p-4">
          <div className="grid grid-cols-2 gap-3 rounded-md border border-line bg-panel p-3">
            <div>
              <div className="text-xs text-mute">Estimated reclaim</div>
              <div className="mt-1 text-lg font-semibold tabular-nums text-safe">
                {formatBytes(result.total_reclaimed_bytes)}
              </div>
            </div>
            <div>
              <div className="text-xs text-mute">Files inspected</div>
              <div className="mt-1 text-lg font-semibold tabular-nums text-ink">
                {result.files_affected.toLocaleString()}
              </div>
            </div>
          </div>

          <div className="max-h-52 divide-y divide-line overflow-auto rounded-md border border-line bg-panel">
            {result.outcomes.map((o) => (
              <div key={o.item_id} className="flex items-center justify-between gap-3 px-3 py-2">
                <div className="min-w-0">
                  <div className="truncate font-mono text-xs text-ink">{o.path}</div>
                  <div className="text-xs text-faint">
                    {o.mode === "direct_delete" ? "Direct delete" : "Quarantine 14 days"}
                    {o.skipped_reason ? ` · ${o.skipped_reason}` : ""}
                    {o.error ? ` · ${o.error}` : ""}
                  </div>
                </div>
                <span className="shrink-0 font-semibold tabular-nums text-safe">
                  {formatBytes(o.reclaimed_bytes)}
                </span>
              </div>
            ))}
          </div>

          {(result.errors.length > 0 || result.outcomes.some((o) => o.skipped_reason)) && (
            <div className="rounded-md bg-review-soft px-3 py-2 text-xs text-review">
              {result.errors.map((error) => (
                <div key={error}>{error}</div>
              ))}
              {result.outcomes
                .filter((outcome) => outcome.skipped_reason)
                .map((outcome) => (
                  <div key={outcome.item_id}>
                    {outcome.path}: {outcome.skipped_reason}
                  </div>
                ))}
            </div>
          )}

          {hasAmber && (
            <button
              type="button"
              onClick={() => setConfirmAmber((v) => !v)}
              className="flex w-full items-start gap-2 rounded-md bg-review-soft p-3 text-left text-xs text-review"
            >
              <span
                className={`mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-sm border ${
                  confirmAmber ? "border-review bg-review text-accent-ink" : "border-line bg-canvas"
                }`}
              >
                {confirmAmber ? "✓" : ""}
              </span>
              <span>
                Archive reviewed items into 14-day quarantine. You can restore them with one click.
              </span>
            </button>
          )}
        </div>

        <div className="flex items-center justify-end gap-2 border-t border-line bg-panel px-4 py-2.5">
          <button
            type="button"
            onClick={onClose}
            className="rounded-md border border-line px-3 py-1.5 text-mute hover:text-ink"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={executing || !confirmAmber}
            onClick={() => onConfirmExecute(confirmAmber)}
            className="rounded-md bg-accent px-3.5 py-1.5 font-medium text-accent-ink hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40"
          >
            {executing ? "Cleaning…" : "Run cleanup"}
          </button>
        </div>
      </div>
    </div>
  );
}

interface RelocationPreviewModalProps {
  plan: RelocationPlan;
  executing: boolean;
  onClose: () => void;
  onConfirmExecute: (allowUnprotected: boolean) => Promise<void>;
}

export function RelocationPreviewModal({
  plan,
  executing,
  onClose,
  onConfirmExecute,
}: RelocationPreviewModalProps) {
  const needsBitLockerAck = Boolean(plan.bitlocker_warning);
  const [ackUnprotected, setAckUnprotected] = useState(false);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="relocation-plan-title"
    >
      <div className="w-full max-w-xl rounded-md border border-line bg-canvas text-sm">
        <div className="flex items-center justify-between border-b border-line bg-panel px-4 py-2.5">
          <h3 id="relocation-plan-title" className="font-semibold text-ink">
            {plan.label}
          </h3>
          <button type="button" onClick={onClose} className="text-mute hover:text-ink">
            Close
          </button>
        </div>

        <div className="space-y-3 p-4">
          <div className="space-y-1.5 rounded-md border border-line bg-panel p-3 text-xs">
            <div>
              <span className="text-mute">From </span>
              <span className="font-mono text-ink">{plan.source_path || "(auto)"}</span>
            </div>
            {plan.destination_path && (
              <div>
                <span className="text-mute">To </span>
                <span className="font-mono text-safe">{plan.destination_path}</span>
              </div>
            )}
            <div>
              <span className="text-mute">Size </span>
              <span className="text-ink">{formatBytes(plan.estimated_bytes)}</span>
              {plan.destination_free_bytes !== null && (
                <span className="text-mute">
                  {" "}
                  · {formatBytes(plan.destination_free_bytes)} free on destination
                </span>
              )}
            </div>
          </div>

          {plan.bitlocker_warning && (
            <button
              type="button"
              onClick={() => setAckUnprotected((v) => !v)}
              className="flex w-full items-start gap-2 rounded-md bg-review-soft p-3 text-left text-xs text-review"
            >
              <span
                className={`mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-sm border ${
                  ackUnprotected ? "border-review bg-review text-accent-ink" : "border-line bg-canvas"
                }`}
              >
                {ackUnprotected ? "✓" : ""}
              </span>
              <span>{plan.bitlocker_warning}</span>
            </button>
          )}

          {plan.warnings.map((w) => (
            <div key={w} className="rounded-md border border-line bg-panel px-3 py-2 text-xs text-mute">
              {w}
            </div>
          ))}

          {plan.blocking_reason && (
            <div className="rounded-md bg-protect-soft px-3 py-2 text-xs text-protect">
              {plan.blocking_reason}
            </div>
          )}
        </div>

        <div className="flex items-center justify-end gap-2 border-t border-line bg-panel px-4 py-2.5">
          <button
            type="button"
            onClick={onClose}
            className="rounded-md border border-line px-3 py-1.5 text-mute hover:text-ink"
          >
            Close
          </button>
          <button
            type="button"
            disabled={!plan.can_execute || executing || (needsBitLockerAck && !ackUnprotected)}
            onClick={() => onConfirmExecute(needsBitLockerAck && ackUnprotected)}
            className="rounded-md bg-accent px-3.5 py-1.5 font-medium text-accent-ink hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40"
          >
            {executing ? "Working…" : "Confirm and run"}
          </button>
        </div>
      </div>
    </div>
  );
}
