import type { DriveInfo } from "../types";
import { formatBytes, formatGb, usedPercent } from "../lib/format";

interface DriveHeaderProps {
  drives: DriveInfo[];
  scanning: boolean;
  reclaimableBytes: number;
  reclaimedSessionBytes: number;
  singleDriveMode: boolean;
  scanDurationMs: number | null;
  onScan: () => void;
}

function bitLockerLabel(status: DriveInfo["bitlocker_status"]): { text: string; cls: string } {
  if (status === "encrypted") {
    return { text: "BitLocker on", cls: "text-safe" };
  }
  if (status === "unencrypted") {
    return { text: "BitLocker off", cls: "text-review" };
  }
  return { text: "BitLocker unknown", cls: "text-faint" };
}

export function DriveHeader({
  drives,
  scanning,
  reclaimableBytes,
  reclaimedSessionBytes,
  singleDriveMode,
  scanDurationMs,
  onScan,
}: DriveHeaderProps) {
  return (
    <section className="border-b border-line bg-canvas px-6 py-4">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex flex-wrap items-center gap-4 text-sm">
          <div>
            <span className="text-mute">Reclaimable </span>
            <span className="font-semibold tabular-nums text-safe">
              {formatGb(reclaimableBytes)}
            </span>
          </div>
          {reclaimedSessionBytes > 0 && (
            <div>
              <span className="text-mute">Reclaimed </span>
              <span className="font-semibold tabular-nums text-ink">
                +{formatGb(reclaimedSessionBytes)}
              </span>
            </div>
          )}
          {singleDriveMode && (
            <span className="rounded bg-muted px-1.5 py-0.5 text-xs text-mute">
              Single drive
            </span>
          )}
          {scanDurationMs !== null && (
            <span className="text-xs text-faint">Scanned in {scanDurationMs} ms</span>
          )}
        </div>

        <button
          type="button"
          onClick={onScan}
          disabled={scanning}
          className="rounded-md bg-accent px-3.5 py-1.5 text-sm font-medium text-accent-ink hover:opacity-90 disabled:cursor-wait disabled:opacity-50"
        >
          {scanning ? "Scanning C: Drive" : "Scan C: Drive"}
        </button>
      </div>

      {scanning && (
        <div className="mt-3 rounded-md border border-line bg-panel px-3.5 py-2 text-xs text-mute">
          <div className="flex items-center justify-between gap-3">
            <span>Scanning C: read-only. Linked folders and OneDrive placeholders are skipped.</span>
          </div>
          <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-muted">
            <div className="h-full w-2/3 rounded-full bg-safe" />
          </div>
        </div>
      )}

      <div className="mt-4 grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
        {drives.length === 0 ? (
          <div className="col-span-full rounded-md border border-line bg-panel px-3.5 py-2.5 text-sm text-mute">
            No volumes scanned yet. Run Scan C: Drive to inspect fixed NTFS drives.
          </div>
        ) : (
          drives.map((drive) => {
            const pct = usedPercent(drive.free_bytes, drive.total_bytes);
            const usedBytes = Math.max(0, drive.total_bytes - drive.free_bytes);
            const isCritical = drive.is_system_drive && pct >= 85;
            const barColor = isCritical ? "bg-protect" : pct >= 70 ? "bg-review" : "bg-safe";
            const bl = bitLockerLabel(drive.bitlocker_status);

            return (
              <div
                key={drive.drive_letter}
                className="rounded-md border border-line bg-panel px-3.5 py-2.5"
              >
                <div className="flex items-center justify-between gap-2 text-sm">
                  <div className="flex items-center gap-2 truncate">
                    <span className="font-semibold text-ink">{drive.drive_letter}</span>
                    <span className="truncate text-mute">{drive.label}</span>
                  </div>
                  <span className={`text-xs ${bl.cls}`}>{bl.text}</span>
                </div>

                <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-muted">
                  <div className={`h-full rounded-full ${barColor}`} style={{ width: `${pct}%` }} />
                </div>

                <div className="mt-2 flex items-center justify-between text-xs tabular-nums">
                  <span className="text-mute">
                    {formatBytes(usedBytes)} / {formatBytes(drive.total_bytes)} ({pct}%)
                  </span>
                  <span className={isCritical ? "text-protect" : "text-safe"}>
                    {formatBytes(drive.free_bytes)} free
                  </span>
                </div>
              </div>
            );
          })
        )}
      </div>
    </section>
  );
}
