import { useMemo, useState } from "react";
import type { DetectedItem, SafetyTier } from "../types";
import { formatBytes } from "../lib/format";
import { TierBadge } from "./TierBadge";

interface AgentScannerTabProps {
  items: DetectedItem[];
  radarItems: DetectedItem[];
  selectedIds: Set<string>;
  searchQuery: string;
  onSearchChange: (q: string) => void;
  onToggleSelect: (id: string) => void;
  onSelectAllGreen: () => void;
  onClearSelection: () => void;
  onAddCustomFolder: (manualPath?: string) => Promise<void>;
  onOpenDryRun: () => void;
  addingFolder: boolean;
}

export function AgentScannerTab({
  items,
  radarItems,
  selectedIds,
  searchQuery,
  onSearchChange,
  onToggleSelect,
  onSelectAllGreen,
  onClearSelection,
  onAddCustomFolder,
  onOpenDryRun,
  addingFolder,
}: AgentScannerTabProps) {
  const [tierFilter, setTierFilter] = useState<"all" | SafetyTier>("all");
  const [manualInputOpen, setManualInputOpen] = useState(false);
  const [manualPath, setManualPath] = useState("");

  const filteredItems = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return items.filter((item) => {
      if (tierFilter !== "all" && item.tier !== tierFilter) return false;
      if (!q) return true;
      return (
        item.app_name.toLowerCase().includes(q) ||
        item.path.toLowerCase().includes(q) ||
        item.relative_label.toLowerCase().includes(q)
      );
    });
  }, [items, searchQuery, tierFilter]);

  const groupedItems = useMemo(() => {
    const groups: { key: string; label: string; rows: DetectedItem[] }[] = [
      { key: "ai_agent", label: "AI coding agents", rows: [] },
      { key: "dev_cache", label: "Dev caches", rows: [] },
      { key: "custom_folder", label: "Custom folders", rows: [] },
      { key: "other", label: "Other targets", rows: [] },
    ];
    for (const item of filteredItems) {
      if (item.category === "ai_agent") groups[0].rows.push(item);
      else if (item.category === "dev_cache") groups[1].rows.push(item);
      else if (item.category === "custom_folder") groups[2].rows.push(item);
      else groups[3].rows.push(item);
    }
    return groups.filter((group) => group.rows.length > 0);
  }, [filteredItems]);

  const tierTotals = useMemo(() => {
    return items.reduce(
      (acc, item) => {
        acc[item.tier] += item.size_bytes;
        return acc;
      },
      { green: 0, amber: 0, red: 0 }
    );
  }, [items]);

  const selectedBytes = useMemo(() => {
    return items
      .filter(
        (i) =>
          selectedIds.has(i.id) &&
          i.tier !== "red" &&
          !i.is_unknown_radar &&
          i.category !== "custom_folder" &&
          i.reclaim_strategy !== "protected"
      )
      .reduce((acc, i) => acc + i.size_bytes, 0);
  }, [items, selectedIds]);

  async function handleCustomSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!manualPath.trim()) return;
    await onAddCustomFolder(manualPath.trim());
    setManualPath("");
    setManualInputOpen(false);
  }

  return (
    <div className="space-y-6">
      <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
        <div className="rounded-md border border-line bg-panel px-3.5 py-2.5 text-sm">
          <div className="text-xs text-safe">Safe to clean</div>
          <div className="mt-1 font-semibold tabular-nums text-ink">{formatBytes(tierTotals.green)}</div>
        </div>
        <div className="rounded-md border border-line bg-panel px-3.5 py-2.5 text-sm">
          <div className="text-xs text-review">Needs review</div>
          <div className="mt-1 font-semibold tabular-nums text-ink">{formatBytes(tierTotals.amber)}</div>
        </div>
        <div className="rounded-md border border-line bg-panel px-3.5 py-2.5 text-sm">
          <div className="text-xs text-protect">Protected</div>
          <div className="mt-1 font-semibold tabular-nums text-ink">{formatBytes(tierTotals.red)}</div>
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 rounded-md border border-line bg-panel px-3.5 py-2.5">
        <div className="flex flex-wrap items-center gap-1 text-sm">
          <input
            type="search"
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            placeholder="Filter agent or path"
            aria-label="Filter agent or path"
            className="mr-2 w-52 rounded-md border border-line bg-canvas px-2 py-1.5 text-sm text-ink placeholder:text-faint focus:border-mute focus:outline-none"
          />
          {(["all", "green", "amber", "red"] as const).map((tier) => {
            const active = tierFilter === tier;
            const label = tier === "all" ? "All" : tier === "green" ? "Safe" : tier === "amber" ? "Review" : "Protected";
            return (
              <button
                key={tier}
                type="button"
                onClick={() => setTierFilter(tier)}
                className={`rounded-md px-2.5 py-1 transition-colors ${
                  active ? "bg-muted text-ink" : "text-mute hover:bg-hover hover:text-ink"
                }`}
              >
                {label}
              </button>
            );
          })}
          {searchQuery && (
            <button
              type="button"
              onClick={() => onSearchChange("")}
              className="ml-2 text-xs text-mute hover:text-ink"
            >
              Clear “{searchQuery}”
            </button>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2 text-sm">
          <button
            type="button"
            onClick={onSelectAllGreen}
            className="rounded-md border border-line bg-canvas px-2.5 py-1 text-ink hover:bg-hover"
          >
            Select safe
          </button>
          {selectedIds.size > 0 && (
            <button
              type="button"
              onClick={onClearSelection}
              className="rounded-md border border-line bg-canvas px-2.5 py-1 text-mute hover:bg-hover hover:text-ink"
            >
              Clear ({selectedIds.size})
            </button>
          )}
          <button
            type="button"
            disabled={addingFolder}
            onClick={() => {
              onAddCustomFolder().catch(() => setManualInputOpen(true));
            }}
            className="rounded-md border border-line bg-canvas px-2.5 py-1 text-ink hover:bg-hover disabled:opacity-40"
          >
            Add custom folder
          </button>
          <button
            type="button"
            disabled={selectedIds.size === 0}
            onClick={onOpenDryRun}
            className="rounded-md bg-safe px-3 py-1 font-medium text-accent-ink hover:opacity-90 disabled:cursor-not-allowed disabled:bg-muted disabled:text-faint"
          >
            Preview cleanup ({formatBytes(selectedBytes)})
          </button>
        </div>
      </div>

      {manualInputOpen && (
        <form
          onSubmit={handleCustomSubmit}
          className="flex flex-wrap items-center gap-2 rounded-md border border-line bg-panel p-3 text-sm"
        >
          <input
            type="text"
            value={manualPath}
            onChange={(e) => setManualPath(e.target.value)}
            placeholder="C:\Users\Dev\AppData\Local\CustomAgentCache"
            className="min-w-[260px] flex-1 rounded-md border border-line bg-canvas px-3 py-1.5 font-mono text-sm text-ink placeholder:text-faint focus:border-mute focus:outline-none"
          />
          <button
            type="submit"
            className="rounded-md bg-accent px-3 py-1.5 font-medium text-accent-ink"
          >
            Track folder
          </button>
          <button
            type="button"
            onClick={() => setManualInputOpen(false)}
            className="rounded-md border border-line px-2.5 py-1.5 text-mute hover:text-ink"
          >
            Cancel
          </button>
        </form>
      )}

      {filteredItems.length === 0 ? (
        <section className="rounded-md border border-line bg-panel px-4 py-6 text-sm text-mute">
          No matching targets. Run Scan C: Drive or clear the active filters.
        </section>
      ) : (
        groupedItems.map((group) => (
          <section key={group.key} className="rounded-md border border-line bg-panel">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-4 py-2.5 text-sm">
              <div className="flex items-center gap-2">
                <span className="font-semibold text-ink">{group.label}</span>
                <span className="text-faint">({group.rows.length})</span>
              </div>
              <span className="text-xs text-faint">Linked folders skipped</span>
            </div>

            <div className="divide-y divide-line">
              {group.rows.map((item) => {
                const selectable =
                  item.tier !== "red" &&
                  item.category !== "custom_folder" &&
                  item.reclaim_strategy !== "protected";
                const checked = selectedIds.has(item.id);
                const lockNote =
                  item.lock_status.state === "process_running"
                    ? `In use by ${item.lock_status.process_names.join(", ")}`
                    : item.lock_status.state === "file_locked"
                      ? item.lock_status.detail
                      : null;

                return (
                  <div
                    key={item.id}
                    onClick={() => {
                      if (selectable) onToggleSelect(item.id);
                    }}
                    role={selectable ? "checkbox" : undefined}
                    aria-checked={selectable ? checked : undefined}
                    tabIndex={selectable ? 0 : undefined}
                    onKeyDown={(e) => {
                      if (selectable && (e.key === " " || e.key === "Enter")) {
                        e.preventDefault();
                        onToggleSelect(item.id);
                      }
                    }}
                    className={`flex items-start gap-3 px-4 py-3 text-sm ${
                      selectable ? "cursor-pointer hover:bg-hover" : "cursor-not-allowed opacity-80"
                    }`}
                  >
                    <span
                      className={`mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-sm border ${
                        !selectable
                          ? "border-line bg-muted"
                          : checked
                            ? "border-safe bg-safe text-accent-ink"
                            : "border-line bg-canvas"
                      }`}
                      aria-hidden="true"
                    >
                      {checked ? "✓" : ""}
                    </span>

                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-semibold text-ink">{item.app_name}</span>
                        <span className="rounded bg-muted px-1.5 py-0.5 text-xs text-mute">
                          {item.relative_label}
                        </span>
                        <TierBadge tier={item.tier} />
                        {item.native_env_var && (
                          <span className="text-xs text-faint">{item.native_env_var}</span>
                        )}
                        {item.session_count !== null && (
                          <span className="text-xs text-mute">{item.session_count} sessions</span>
                        )}
                        {item.orphaned && <span className="text-xs text-review">Orphaned</span>}
                        {lockNote && <span className="text-xs text-protect">{lockNote}</span>}
                      </div>
                      <div className="mt-1 truncate font-mono text-xs text-faint">{item.path}</div>
                      <div className="mt-0.5 text-xs text-mute">{item.reason}</div>
                    </div>

                    <div className="shrink-0 text-right tabular-nums">
                      <div className="font-semibold text-ink">{formatBytes(item.size_bytes)}</div>
                      <div className="mt-0.5 text-xs text-faint">
                        {item.reclaim_strategy.replace(/_/g, " ")}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        ))
      )}

      <section className="rounded-md border border-line bg-panel">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-4 py-2.5 text-sm">
          <div className="flex items-center gap-2">
            <span className="font-semibold text-review">Unknown heavy folders</span>
            <span className="text-faint">({radarItems.length})</span>
          </div>
          <span className="text-xs text-faint">Review only until added to rules</span>
        </div>

        <div className="divide-y divide-line">
          {radarItems.length === 0 ? (
            <div className="px-4 py-5 text-sm text-mute">
              No unlisted heavy folders turned up outside rules.json.
            </div>
          ) : (
            radarItems.map((item) => (
              <div key={item.id} className="flex items-start gap-3 px-4 py-3 text-sm hover:bg-hover">
                <span className="mt-0.5 h-4 w-4 shrink-0 rounded-sm border border-line bg-muted" aria-hidden="true" />
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-semibold text-ink">{item.app_name}</span>
                    <TierBadge tier="amber" />
                    <span className="text-xs text-faint">Review only</span>
                  </div>
                  <div className="mt-1 truncate font-mono text-xs text-faint">{item.path}</div>
                  <div className="mt-0.5 text-xs text-mute">{item.reason}</div>
                </div>
                <div className="shrink-0 font-semibold tabular-nums text-review">
                  {formatBytes(item.size_bytes)}
                </div>
              </div>
            ))
          )}
        </div>
      </section>
    </div>
  );
}
