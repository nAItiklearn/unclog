import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  ActiveTab,
  CleanupResult,
  QuarantineEntry,
  RelocationPlan,
  RelocationRequest,
  RulesBundle,
  ScanReport,
  SecretScanReport,
  TokenTaxReport,
  McpProfile,
  SessionIndexReport,
  SessionHit,
  HandoffBrief,
  QuotaBurnReport,
  SnapshotInfo,
  WorktreeInfo,
  SyncPreview,
  CompressPreview,
} from "./types";
import {
  addCustomFolder,
  executeRelocation,
  exportDiagnosticLog,
  getRulesBundle,
  isTauriRuntime,
  listQuarantine,
  pickCustomFolder,
  planRelocation,
  previewOrRunCleanup,
  refreshRules,
  restoreQuarantineEntry,
  scanSystem,
  scanSecrets,
  previewSecretRemediation,
  applySecretRemediation,
  rollbackSecretRemediation,
  openExternalUrl,
  scanTokenTax,
  listMcpProfiles,
  saveMcpProfile,
  previewMcpProfile,
  applyMcpProfile,
  rollbackMcpProfile,
  rebuildSessionIndex,
  searchSessions,
  generateHandoffSelected,
  openSession,
  exportSession,
  scanQuotaBurn,
  previewTokenKillerFix,
  applyTokenKillerFix,
  createSnapshot,
  listSnapshots,
  previewSnapshotRestore,
  restoreSnapshot,
  listWorktrees,
  previewWorktree,
  worktreeOverlapWarning,
  createWorktree,
  previewWorktreeMerge,
  mergeWorktree,
  previewWorktreeDiscard,
  discardWorktree,
  launchWorktree,
  previewRulesSync,
  applyRulesSync,
  previewLzxCompress,
  applyLzxCompress,
  undoLzxCompress,
  getDataDir,
  readWslConfig,
  previewWslConfig,
  applyWslConfig,
  previewColdCompress,
  applyColdCompress,
  readWslRam,
  discardRelocationRollback,
} from "./lib/ipc";
import { applyTheme, readStoredTheme, type ThemeMode } from "./lib/theme";
import { DriveHeader } from "./components/DriveHeader";
import { AgentScannerTab } from "./components/AgentScannerTab";
import { CleanerQuarantineTab } from "./components/CleanerQuarantineTab";
import { WslRelocatorTab } from "./components/WslRelocatorTab";
import { SettingsRulesTab } from "./components/SettingsRulesTab";
import { SecretShieldTab } from "./components/SecretShieldTab";
import { TokenTaxTab } from "./components/TokenTaxTab";
import { SessionHandoffTab } from "./components/SessionHandoffTab";
import { QuotaRadarTab } from "./components/QuotaRadarTab";
import { TimeMachineTab } from "./components/TimeMachineTab";
import { WorktreeStudioTab } from "./components/WorktreeStudioTab";
import { RuleSyncTab } from "./components/RuleSyncTab";
import { DryRunCleanupModal, RelocationPreviewModal } from "./components/DryRunModal";

const NAV_ITEMS: { id: ActiveTab; label: string; group: "Workspace" | "System" }[] = [
  { id: "scanner", label: "AI Agents & Radar", group: "Workspace" },
  { id: "cleaner", label: "Cleaner & Quarantine", group: "Workspace" },
  { id: "relocator", label: "WSL2 & Relocator", group: "Workspace" },
  { id: "secrets", label: "Secret Shield", group: "Workspace" },
  { id: "tokens", label: "Token Tax", group: "Workspace" },
  { id: "sessions", label: "Handoff & Search", group: "Workspace" },
  { id: "quota", label: "Quota Radar", group: "Workspace" },
  { id: "timemachine", label: "Time Machine", group: "Workspace" },
  { id: "worktrees", label: "Worktrees", group: "Workspace" },
  { id: "rulesync", label: "Rules Sync", group: "Workspace" },
  { id: "settings", label: "Settings & Rules", group: "System" },
];

export default function App() {
  const [theme, setTheme] = useState<ThemeMode>(() => readStoredTheme());
  const [activeTab, setActiveTab] = useState<ActiveTab>("scanner");
  const [searchQuery, setSearchQuery] = useState("");
  const [report, setReport] = useState<ScanReport | null>(null);
  const [rulesBundle, setRulesBundle] = useState<RulesBundle | null>(null);
  const [quarantine, setQuarantine] = useState<QuarantineEntry[]>([]);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [scanning, setScanning] = useState(false);
  const [addingFolder, setAddingFolder] = useState(false);
  const [restoringId, setRestoringId] = useState<string | null>(null);
  const [reclaimedSessionBytes, setReclaimedSessionBytes] = useState(0);
  const [lastCleanupResult, setLastCleanupResult] = useState<CleanupResult | null>(null);
  const [dryRunPreview, setDryRunPreview] = useState<CleanupResult | null>(null);
  const [executingCleanup, setExecutingCleanup] = useState(false);
  const [relocationPlan, setRelocationPlan] = useState<RelocationPlan | null>(null);
  const [pendingRelocationReq, setPendingRelocationReq] = useState<RelocationRequest | null>(null);
  const [executingRelocation, setExecutingRelocation] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [secretReport, setSecretReport] = useState<SecretScanReport | null>(null);
  const [secretScanning, setSecretScanning] = useState(false);
  const [secretProjectPath, setSecretProjectPath] = useState("");
  const [secretPreview, setSecretPreview] = useState<string[]>([]);
  const [dataDir, setDataDirState] = useState("");
  const [worktreeName, setWorktreeName] = useState("agent-parallel");
  const [worktreeBase, setWorktreeBase] = useState("HEAD");
  const [worktreeCopyFiles, setWorktreeCopyFiles] = useState(".env,.env.local");
  const [worktreeLaunchTool, setWorktreeLaunchTool] = useState("cursor");
  const [rulesMaster, setRulesMaster] = useState("AGENTS.md");
  const [rulesIgnoreMaster, setRulesIgnoreMaster] = useState(".cursorignore");
  const [rulesGitExclude, setRulesGitExclude] = useState(false);
  const [rulesSyncSkills, setRulesSyncSkills] = useState(true);
  const [handoffTool, setHandoffTool] = useState("");
  const [handoffSession, setHandoffSession] = useState("");
  const [handoffBudget, setHandoffBudget] = useState(1200);
  const [openedSession, setOpenedSession] = useState<string | null>(null);
  const [killerPreview, setKillerPreview] = useState<string | null>(null);
  const [wslMemory, setWslMemory] = useState("8GB");
  const [wslProcessors, setWslProcessors] = useState("4");
  const [wslPreview, setWslPreview] = useState<string | null>(null);
  const [coldPreview, setColdPreview] = useState<string[]>([]);
  const [compressPath, setCompressPath] = useState("");
  const [tokenReport, setTokenReport] = useState<TokenTaxReport | null>(null);
  const [tokenScanning, setTokenScanning] = useState(false);
  const [mcpProfiles, setMcpProfiles] = useState<McpProfile[]>([]);
  const [profilePreview, setProfilePreview] = useState<string[]>([]);
  const [sessionIndex, setSessionIndex] = useState<SessionIndexReport | null>(null);
  const [sessionHits, setSessionHits] = useState<SessionHit[]>([]);
  const [handoffBrief, setHandoffBrief] = useState<HandoffBrief | null>(null);
  const [sessionBusy, setSessionBusy] = useState(false);
  const [sessionQuery, setSessionQuery] = useState("scanner");
  const [quotaReport, setQuotaReport] = useState<QuotaBurnReport | null>(null);
  const [quotaScanning, setQuotaScanning] = useState(false);
  const [snapshots, setSnapshots] = useState<SnapshotInfo[]>([]);
  const [snapshotPreview, setSnapshotPreview] = useState<string[]>([]);
  const [snapshotBusy, setSnapshotBusy] = useState(false);
  const [worktrees, setWorktrees] = useState<WorktreeInfo[]>([]);
  const [worktreePreview, setWorktreePreview] = useState<string | null>(null);
  const [worktreeOverlap, setWorktreeOverlap] = useState<string | null>(null);
  const [worktreeBusy, setWorktreeBusy] = useState(false);
  const [syncPreview, setSyncPreview] = useState<SyncPreview[]>([]);
  const [compressPreview, setCompressPreview] = useState<CompressPreview | null>(null);
  const [rulesBusy, setRulesBusy] = useState(false);
  const [wslConfigText, setWslConfigText] = useState<string | null>(null);
  const [wslRamText, setWslRamText] = useState<string | null>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);

  const notify = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 5000);
  }, []);

  const handleQuotaScan = useCallback(async () => {
    setQuotaScanning(true);
    try {
      const next = await scanQuotaBurn(secretProjectPath);
      setQuotaReport(next);
      if (next.loop_alerts.length > 0) {
        notify(next.loop_alerts[0] ?? "Runaway loop detected.");
      }
    } catch (err) {
      notify(`Quota scan failed: ${String(err)}`);
    } finally {
      setQuotaScanning(false);
    }
  }, [notify, secretProjectPath]);

  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

  useEffect(() => {
    void getDataDir()
      .then((value) => setDataDirState(value))
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    if (activeTab === "timemachine") {
      void listSnapshots()
        .then(setSnapshots)
        .catch(() => undefined);
    }
    if (activeTab === "tokens") {
      void listMcpProfiles()
        .then(setMcpProfiles)
        .catch(() => undefined);
    }
  }, [activeTab]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    if (isTauriRuntime()) {
      void import("@tauri-apps/api/event").then(({ listen }) => {
        void listen("unclog-handoff-hotkey", () => {
          setActiveTab("sessions");
        }).then((stop) => {
          unlisten = stop;
        });
      });
    }
    function onHotkey(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "h") {
        e.preventDefault();
        setActiveTab("sessions");
      }
    }
    window.addEventListener("keydown", onHotkey);
    return () => {
      unlisten?.();
      window.removeEventListener("keydown", onHotkey);
    };
  }, []);

  const runScan = useCallback(async () => {
    setScanning(true);
    try {
      const [nextReport, nextQuarantine, bundle] = await Promise.all([
        scanSystem(),
        listQuarantine(),
        getRulesBundle(),
      ]);
      setReport(nextReport);
      setQuarantine(nextQuarantine);
      setRulesBundle(bundle);
      setSelectedIds(
        new Set(nextReport.items.filter((i) => i.tier === "green").map((i) => i.id))
      );
    } catch (err) {
      notify(`Scan failed: ${String(err)}`);
    } finally {
      setScanning(false);
    }
  }, [notify]);

  useEffect(() => {
    void runScan();
  }, [runScan]);

  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setActiveTab("scanner");
        searchInputRef.current?.focus();
      } else if (e.key === "Escape") {
        setDryRunPreview(null);
        setRelocationPlan(null);
        setPendingRelocationReq(null);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const allItems = useMemo(() => {
    if (!report) return [];
    return report.items.filter((item) => !item.is_unknown_radar);
  }, [report]);

  const selectedItems = useMemo(
    () =>
      allItems.filter(
        (item) =>
          selectedIds.has(item.id) &&
          item.tier !== "red" &&
          !item.is_unknown_radar &&
          item.category !== "custom_folder" &&
          item.reclaim_strategy !== "protected"
      ),
    [allItems, selectedIds]
  );

  function toggleSelect(id: string) {
    const item = allItems.find((entry) => entry.id === id);
    if (
      !item ||
      item.tier === "red" ||
      item.is_unknown_radar ||
      item.category === "custom_folder" ||
      item.reclaim_strategy === "protected"
    ) {
      return;
    }
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function selectAllGreen() {
    if (!report) return;
    setSelectedIds(new Set(report.items.filter((i) => i.tier === "green").map((i) => i.id)));
  }

  async function handleAddCustomFolder(manualPath?: string) {
    setAddingFolder(true);
    try {
      const chosen = manualPath ?? (await pickCustomFolder());
      if (!chosen) {
        throw new Error("no-dialog");
      }
      const added = await addCustomFolder(chosen);
      setReport((prev) =>
        prev
          ? {
              ...prev,
              items: [added, ...prev.items.filter((item) => item.id !== added.id)],
              amber_reclaimable_bytes: prev.amber_reclaimable_bytes + added.size_bytes,
              total_reclaimable_bytes: prev.total_reclaimable_bytes + added.size_bytes,
            }
          : prev
      );
      notify(`Tracking ${added.app_name}.`);
    } catch (err) {
      if (!manualPath && String(err).includes("no-dialog")) {
        throw err;
      }
      notify(`Could not add folder: ${String(err)}`);
    } finally {
      setAddingFolder(false);
    }
  }

  async function handleOpenDryRun() {
    if (selectedItems.length === 0) return;
    try {
      const preview = await previewOrRunCleanup({
        dry_run: true,
        allow_amber: true,
        targets: selectedItems.map((item) => ({
          item_id: item.id,
          app_name: item.app_name,
          path: item.path,
          mode:
            item.reclaim_strategy === "pnpm_store_prune"
              ? "pnpm_store_prune"
              : item.tier === "green"
                ? "direct_delete"
                : "zstd_quarantine",
          expected_bytes: item.size_bytes,
        })),
      });
      setDryRunPreview(preview);
    } catch (err) {
      notify(`Dry-run preview failed: ${String(err)}`);
    }
  }

  async function handleConfirmCleanup(allowAmber: boolean) {
    if (selectedItems.length === 0) return;
    setExecutingCleanup(true);
    try {
      const res = await previewOrRunCleanup({
        dry_run: false,
        allow_amber: allowAmber,
        targets: selectedItems.map((item) => ({
          item_id: item.id,
          app_name: item.app_name,
          path: item.path,
          mode:
            item.reclaim_strategy === "pnpm_store_prune"
              ? "pnpm_store_prune"
              : item.tier === "green"
                ? "direct_delete"
                : "zstd_quarantine",
          expected_bytes: item.size_bytes,
        })),
      });
      setLastCleanupResult(res);
      setReclaimedSessionBytes((prev) => prev + res.total_reclaimed_bytes);
      setDryRunPreview(null);
      const skipped = res.outcomes
        .filter((outcome) => outcome.skipped_reason)
        .map((outcome) => outcome.skipped_reason)
        .filter((reason): reason is string => Boolean(reason));
      const problems = [...res.errors, ...skipped];
      if (problems.length > 0) {
        notify(problems.join(" · "));
      } else {
        notify("Cleanup completed.");
      }
      await runScan();
    } catch (err) {
      notify(`Cleanup failed: ${String(err)}`);
    } finally {
      setExecutingCleanup(false);
    }
  }

  async function handleRestoreQuarantine(id: string) {
    setRestoringId(id);
    try {
      const restored = await restoreQuarantineEntry(id);
      setQuarantine((prev) => prev.map((e) => (e.id === id ? restored : e)));
      notify(`Restored ${restored.app_name}.`);
    } catch (err) {
      notify(`Restore failed: ${String(err)}`);
    } finally {
      setRestoringId(null);
    }
  }

  async function handleRequestRelocationPlan(req: RelocationRequest) {
    try {
      const plan = await planRelocation(req);
      setRelocationPlan(plan);
      setPendingRelocationReq(req);
    } catch (err) {
      notify(`Relocation preview failed: ${String(err)}`);
    }
  }

  async function handleDiscardRollback(envVar: string) {
    const confirmed = window.confirm(
      `Delete the C: rollback copy for ${envVar}? This cannot be undone.`
    );
    if (!confirmed) return;
    try {
      const reclaimed = await discardRelocationRollback(envVar);
      setReclaimedSessionBytes((prev) => prev + reclaimed);
      notify(`Removed C: rollback copy for ${envVar}.`);
      await runScan();
    } catch (err) {
      notify(`Could not delete rollback copy: ${String(err)}`);
    }
  }

  async function handleConfirmRelocation(allowUnprotected: boolean) {
    if (!pendingRelocationReq) return;
    setExecutingRelocation(true);
    try {
      const res = await executeRelocation({
        ...pendingRelocationReq,
        allow_unprotected_destination: allowUnprotected,
        dry_run: false,
      });
      setRelocationPlan(null);
      setPendingRelocationReq(null);
      if (res.error) {
        notify(res.error);
      } else {
        setReclaimedSessionBytes((prev) => prev + res.reclaimed_bytes);
        notify(res.warnings[0] ?? "Relocation completed.");
        await runScan();
      }
    } catch (err) {
      notify(`Relocation failed: ${String(err)}`);
    } finally {
      setExecutingRelocation(false);
    }
  }

  const inTauri = isTauriRuntime();
  const activeQuarantine = quarantine.filter((q) => !q.restored).length;

  return (
    <div className="flex min-h-screen flex-col bg-canvas text-ink">
      <header className="flex h-14 items-center justify-between border-b border-line bg-canvas px-4">
        <div className="flex items-center gap-6">
          <div className="flex items-center gap-2 text-sm font-semibold tracking-wide text-ink">
            <span className="inline-block h-3.5 w-3.5 rounded-sm bg-safe" />
            <span>Unclog</span>
          </div>

          <nav className="flex items-center gap-1 overflow-x-auto text-sm lg:hidden">
            {NAV_ITEMS.map((tab) => {
              const active = activeTab === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setActiveTab(tab.id)}
                  className={`rounded-md px-2.5 py-1.5 transition-colors ${
                    active ? "bg-muted text-ink" : "text-mute hover:bg-hover hover:text-ink"
                  }`}
                >
                  {tab.label}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="flex items-center gap-2 text-sm">
          <div className="relative hidden sm:block">
            <input
              ref={searchInputRef}
              type="text"
              value={searchQuery}
              onChange={(e) => {
                setSearchQuery(e.target.value);
                if (activeTab !== "scanner") setActiveTab("scanner");
              }}
              placeholder="Search items"
              aria-label="Search detected items"
              className="w-48 rounded-md border border-line bg-panel px-2.5 py-1.5 pr-14 text-sm text-ink placeholder:text-faint focus:border-mute focus:outline-none"
            />
            <span className="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 text-[11px] text-faint">
              Ctrl K
            </span>
          </div>
          {!inTauri && (
            <span className="rounded bg-review-soft px-1.5 py-0.5 text-[11px] text-review">
              Preview
            </span>
          )}
          <button
            type="button"
            onClick={() => setTheme((cur) => (cur === "dark" ? "light" : "dark"))}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink hover:bg-hover"
            aria-label={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
          >
            {theme === "dark" ? "Light theme" : "Dark theme"}
          </button>
          <label className="hidden items-center gap-2 text-xs text-mute lg:flex">
            Project
            <input
              type="text"
              value={secretProjectPath}
              onChange={(e) => setSecretProjectPath(e.target.value)}
              placeholder="Choose a project folder"
              className="w-56 rounded-md border border-line bg-panel px-2 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
            />
          </label>
          <span className="hidden text-xs text-faint sm:inline">Free · local</span>
        </div>
      </header>

      <div className="flex flex-1">
        <aside className="hidden w-60 shrink-0 border-r border-line bg-canvas px-3 py-5 lg:block">
          <div className="sticky top-5 space-y-6 text-sm">
            {(["Workspace", "System"] as const).map((group) => (
              <div key={group}>
                <div className="mb-2 px-2 text-xs text-faint">{group}</div>
                <div className="space-y-1">
                  {NAV_ITEMS.filter((n) => n.group === group).map((item) => {
                    const active = activeTab === item.id;
                    return (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => setActiveTab(item.id)}
                        className={`flex w-full items-center rounded-md px-2 py-1.5 text-left transition-colors ${
                          active ? "bg-muted text-ink" : "text-mute hover:bg-hover hover:text-ink"
                        }`}
                      >
                        {item.label}
                      </button>
                    );
                  })}
                </div>
              </div>
            ))}

            <div className="border-t border-line px-2 pt-4 text-xs leading-6 text-mute">
              <div>{selectedIds.size} selected</div>
              <div>{activeQuarantine} in quarantine</div>
              <div>
                {(report?.wsl_distros.length ?? 0) === 1
                  ? "1 WSL disk"
                  : `${report?.wsl_distros.length ?? 0} WSL disks`}
              </div>
            </div>
          </div>
        </aside>

        <div className="flex min-w-0 flex-1 flex-col">
          <DriveHeader
            drives={report?.drives ?? []}
            scanning={scanning}
            reclaimableBytes={report?.total_reclaimable_bytes ?? 0}
            reclaimedSessionBytes={reclaimedSessionBytes}
            singleDriveMode={report?.single_drive_mode ?? false}
            scanDurationMs={report?.scan_duration_ms ?? null}
            onScan={() => void runScan()}
          />

          <main className="mx-auto w-full max-w-5xl flex-1 px-6 py-6">
            {report?.warnings && report.warnings.length > 0 && (
              <div className="mb-4 rounded-md border border-line bg-review-soft px-3.5 py-2 text-sm text-review">
                {report.warnings[0]}
                {report.warnings.length > 1 ? ` (+${report.warnings.length - 1} more)` : ""}
              </div>
            )}
            {activeTab === "scanner" && (
              <AgentScannerTab
                items={report?.items ?? []}
                radarItems={report?.unknown_radar_items ?? []}
                selectedIds={selectedIds}
                searchQuery={searchQuery}
                onSearchChange={setSearchQuery}
                onToggleSelect={toggleSelect}
                onSelectAllGreen={selectAllGreen}
                onClearSelection={() => setSelectedIds(new Set())}
                onAddCustomFolder={handleAddCustomFolder}
                onOpenDryRun={() => void handleOpenDryRun()}
                addingFolder={addingFolder}
              />
            )}

            {activeTab === "cleaner" && (
              <CleanerQuarantineTab
                selectedItems={selectedItems}
                quarantineEntries={quarantine}
                lastCleanupResult={lastCleanupResult}
                reclaimedSessionBytes={reclaimedSessionBytes}
                restoringId={restoringId}
                onOpenDryRun={() => void handleOpenDryRun()}
                onRestoreEntry={handleRestoreQuarantine}
              />
            )}

            {activeTab === "relocator" && (
              <WslRelocatorTab
                drives={report?.drives ?? []}
                items={report?.items ?? []}
                singleDriveMode={report?.single_drive_mode ?? false}
                wslDistros={report?.wsl_distros ?? []}
                onRequestPlan={handleRequestRelocationPlan}
                onDiscardRollback={handleDiscardRollback}
                wslConfigText={wslConfigText}
                wslRamText={wslRamText}
                onReadWslConfig={async () => {
                  try {
                    setWslConfigText(await readWslConfig());
                  } catch (err) {
                    notify(`Could not read .wslconfig: ${String(err)}`);
                  }
                }}
                onReadWslRam={async () => {
                  try {
                    setWslRamText(await readWslRam());
                  } catch (err) {
                    notify(`Could not read WSL RAM: ${String(err)}`);
                  }
                }}
                dataDir={dataDir}
                wslMemory={wslMemory}
                wslProcessors={wslProcessors}
                wslPreview={wslPreview}
                coldPreview={coldPreview}
                onWslMemoryChange={setWslMemory}
                onWslProcessorsChange={setWslProcessors}
                onPreviewWslConfig={async () => {
                  try {
                    setWslPreview(await previewWslConfig(wslMemory, wslProcessors));
                    notify("WSL config preview ready. No file was changed.");
                  } catch (err) {
                    notify(`WSL config preview failed: ${String(err)}`);
                  }
                }}
                onApplyWslConfig={async () => {
                  if (!wslPreview) {
                    notify("Preview .wslconfig before applying.");
                    return;
                  }
                  const confirmed = window.confirm("Write .wslconfig with the previewed memory and processors?");
                  if (!confirmed) return;
                  try {
                    notify(await applyWslConfig(wslMemory, wslProcessors));
                  } catch (err) {
                    notify(`WSL config apply failed: ${String(err)}`);
                  }
                }}
                onPreviewCold={async () => {
                  try {
                    setColdPreview(await previewColdCompress());
                    notify("Cold compression preview ready. No transcripts were changed.");
                  } catch (err) {
                    notify(`Cold compression preview failed: ${String(err)}`);
                  }
                }}
                onApplyCold={async () => {
                  if (coldPreview.length === 0) {
                    notify("Preview cold compression first.");
                    return;
                  }
                  const confirmed = window.confirm("Compress transcripts older than 30 days into the Unclog data folder?");
                  if (!confirmed) return;
                  try {
                    const count = await applyColdCompress();
                    notify(`Compressed ${count} cold transcripts.`);
                  } catch (err) {
                    notify(`Cold compression failed: ${String(err)}`);
                  }
                }}
                compressPath={compressPath}
                compressPreview={compressPreview}
                onCompressPathChange={setCompressPath}
                onPreviewCompress={async () => {
                  try {
                    if (!compressPath.trim()) {
                      notify("Choose a folder before previewing compression.");
                      return;
                    }
                    setCompressPreview(await previewLzxCompress(compressPath));
                    notify("Compression preview ready. compact was not executed.");
                  } catch (err) {
                    notify(`Compression preview failed: ${String(err)}`);
                  }
                }}
                onApplyCompress={async () => {
                  if (!compressPreview) {
                    notify("Preview a folder before compressing.");
                    return;
                  }
                  const confirmed = window.confirm(
                    `Compress ${compressPreview.path} with NTFS LZX?`,
                  );
                  if (!confirmed) return;
                  try {
                    await applyLzxCompress(compressPreview.path);
                    notify("LZX compression finished.");
                  } catch (err) {
                    notify(`Compression failed: ${String(err)}`);
                  }
                }}
                onUndoCompress={async () => {
                  if (!compressPreview) {
                    notify("Preview a folder before undoing compression.");
                    return;
                  }
                  const confirmed = window.confirm(
                    `Undo LZX compression on ${compressPreview.path}?`,
                  );
                  if (!confirmed) return;
                  try {
                    await undoLzxCompress(compressPreview.path);
                    notify("LZX compression undone.");
                  } catch (err) {
                    notify(`Compression undo failed: ${String(err)}`);
                  }
                }}
              />
            )}

            {activeTab === "secrets" && (
              <SecretShieldTab
                report={secretReport}
                scanning={secretScanning}
                projectPath={secretProjectPath}
                previewLines={secretPreview}
                onProjectPathChange={setSecretProjectPath}
                onScan={async () => {
                  setSecretScanning(true);
                  try {
                    const next = await scanSecrets(secretProjectPath);
                    setSecretReport(next);
                    notify(
                      next.findings.length === 0
                        ? "Secret scan finished with no known provider keys."
                        : `Secret scan found ${next.findings.length} masked hit(s).`,
                    );
                  } catch (err) {
                    notify(`Secret scan failed: ${String(err)}`);
                  } finally {
                    setSecretScanning(false);
                  }
                }}
                onPreviewRemediation={async () => {
                  try {
                    const lines = await previewSecretRemediation(secretProjectPath);
                    setSecretPreview(lines);
                    notify("Remediation preview ready. No files were changed.");
                  } catch (err) {
                    notify(`Remediation preview failed: ${String(err)}`);
                  }
                }}
                onApplyRemediation={async () => {
                  if (secretPreview.length === 0) {
                    notify("Preview remediation first.");
                    return;
                  }
                  const confirmed = window.confirm(
                    "Rewrite supported tool configs to environment placeholders? A backup will be stored in the Unclog data folder.",
                  );
                  if (!confirmed) return;
                  try {
                    const lines = await applySecretRemediation(secretProjectPath);
                    notify(lines[0] ?? "Remediation finished.");
                  } catch (err) {
                    notify(`Remediation failed: ${String(err)}`);
                  }
                }}
                onRollbackRemediation={async () => {
                  const confirmed = window.confirm("Restore the latest secret remediation backup?");
                  if (!confirmed) return;
                  try {
                    notify(await rollbackSecretRemediation());
                  } catch (err) {
                    notify(`Remediation rollback failed: ${String(err)}`);
                  }
                }}
              />
            )}

            {activeTab === "tokens" && (
              <TokenTaxTab
                report={tokenReport}
                profiles={mcpProfiles}
                scanning={tokenScanning}
                projectPath={secretProjectPath}
                previewLines={profilePreview}
                onProjectPathChange={setSecretProjectPath}
                onScan={async () => {
                  setTokenScanning(true);
                  try {
                    const [next, profiles] = await Promise.all([
                      scanTokenTax(secretProjectPath),
                      listMcpProfiles(),
                    ]);
                    setTokenReport(next);
                    setMcpProfiles(profiles);
                    notify(`Token tax estimate: ${next.total_tokens} tokens.`);
                  } catch (err) {
                    notify(`Token tax scan failed: ${String(err)}`);
                  } finally {
                    setTokenScanning(false);
                  }
                }}
                onSaveProfile={async (name, disabledServers) => {
                  try {
                    const profiles = await saveMcpProfile({
                      name,
                      disabled_servers: disabledServers,
                    });
                    setMcpProfiles(profiles);
                    notify(`Saved MCP profile ${name} in the Unclog data folder.`);
                  } catch (err) {
                    notify(`Could not save profile: ${String(err)}`);
                  }
                }}
                onPreviewProfile={async (name) => {
                  try {
                    const lines = await previewMcpProfile(name);
                    setProfilePreview(lines);
                    notify("Profile preview ready. No config files were changed.");
                  } catch (err) {
                    notify(`Profile preview failed: ${String(err)}`);
                  }
                }}
                onApplyProfile={async (name) => {
                  if (profilePreview.length === 0) {
                    notify("Preview the profile before applying it.");
                    return;
                  }
                  const confirmed = window.confirm(
                    `Apply MCP profile ${name} to local tool configs? Backups stay in the Unclog data folder.`,
                  );
                  if (!confirmed) return;
                  try {
                    const changed = await applyMcpProfile(name);
                    notify(`Updated ${changed.length} MCP config file(s).`);
                  } catch (err) {
                    notify(`Profile apply failed: ${String(err)}`);
                  }
                }}
                onRollbackProfile={async () => {
                  try {
                    const restored = await rollbackMcpProfile();
                    notify(`Rolled back ${restored.length} MCP config file(s).`);
                  } catch (err) {
                    notify(`Profile rollback failed: ${String(err)}`);
                  }
                }}
              />
            )}

            {activeTab === "sessions" && (
              <SessionHandoffTab
                indexReport={sessionIndex}
                hits={sessionHits}
                brief={handoffBrief}
                busy={sessionBusy}
                query={sessionQuery}
                onQueryChange={setSessionQuery}
                onRebuild={async () => {
                  setSessionBusy(true);
                  try {
                    const report = await rebuildSessionIndex();
                    setSessionIndex(report);
                    notify(`Indexed ${report.indexed} local sessions.`);
                  } catch (err) {
                    notify(`Session index failed: ${String(err)}`);
                  } finally {
                    setSessionBusy(false);
                  }
                }}
                onSearch={async () => {
                  setSessionBusy(true);
                  try {
                    const hits = await searchSessions(sessionQuery);
                    setSessionHits(hits);
                    notify(`Found ${hits.length} session hit(s).`);
                  } catch (err) {
                    notify(`Session search failed: ${String(err)}`);
                  } finally {
                    setSessionBusy(false);
                  }
                }}
                sourceTool={handoffTool}
                selectedSession={handoffSession}
                tokenBudget={handoffBudget}
                openedSession={openedSession}
                onSourceToolChange={setHandoffTool}
                onSelectedSessionChange={setHandoffSession}
                onTokenBudgetChange={setHandoffBudget}
                onOpenSession={async (id) => {
                  try {
                    setOpenedSession(await openSession(id));
                  } catch (err) {
                    notify(`Could not open session: ${String(err)}`);
                  }
                }}
                onExportSession={async (id) => {
                  try {
                    notify(`Exported session to ${await exportSession(id)}`);
                  } catch (err) {
                    notify(`Could not export session: ${String(err)}`);
                  }
                }}
                onHandoff={async () => {
                  setSessionBusy(true);
                  try {
                    const brief = await generateHandoffSelected(
                      secretProjectPath,
                      handoffTool,
                      handoffSession,
                      handoffBudget,
                    );
                    setHandoffBrief(brief);
                    notify(`Handoff brief ready from ${brief.source_tool}.`);
                  } catch (err) {
                    notify(`Handoff failed: ${String(err)}`);
                  } finally {
                    setSessionBusy(false);
                  }
                }}
              />
            )}

            {activeTab === "quota" && (
              <QuotaRadarTab
                report={quotaReport}
                scanning={quotaScanning}
                onScan={handleQuotaScan}
                killerPreview={killerPreview}
                onPreviewKiller={async (killer) => {
                  try {
                    setKillerPreview(await previewTokenKillerFix(secretProjectPath, killer));
                  } catch (err) {
                    notify(`Token killer preview failed: ${String(err)}`);
                  }
                }}
                onApplyKiller={async (killer) => {
                  if (!killerPreview) {
                    notify("Preview the token killer fix first.");
                    return;
                  }
                  const confirmed = window.confirm(`Apply this token killer fix?\n${killerPreview}`);
                  if (!confirmed) return;
                  try {
                    notify(await applyTokenKillerFix(secretProjectPath, killer));
                  } catch (err) {
                    notify(`Token killer fix failed: ${String(err)}`);
                  }
                }}
              />
            )}

            {activeTab === "timemachine" && (
              <TimeMachineTab
                snapshots={snapshots}
                preview={snapshotPreview}
                busy={snapshotBusy}
                onCreate={async () => {
                  setSnapshotBusy(true);
                  try {
                    const snap = await createSnapshot(secretProjectPath);
                    setSnapshots(await listSnapshots());
                    notify(`Snapshot ${snap.id} stored in the Unclog data folder.`);
                  } catch (err) {
                    notify(`Snapshot failed: ${String(err)}`);
                  } finally {
                    setSnapshotBusy(false);
                  }
                }}
                onRefresh={async () => {
                  setSnapshotBusy(true);
                  try {
                    setSnapshots(await listSnapshots());
                  } catch (err) {
                    notify(`Could not list snapshots: ${String(err)}`);
                  } finally {
                    setSnapshotBusy(false);
                  }
                }}
                onPreviewRestore={async (id) => {
                  setSnapshotBusy(true);
                  try {
                    setSnapshotPreview(await previewSnapshotRestore(id, secretProjectPath));
                    notify("Restore preview ready. No project files were changed.");
                  } catch (err) {
                    notify(`Restore preview failed: ${String(err)}`);
                  } finally {
                    setSnapshotBusy(false);
                  }
                }}
                onRestore={async (id) => {
                  if (snapshotPreview.length === 0) {
                    notify("Preview restore before rewriting project files.");
                    return;
                  }
                  const confirmed = window.confirm(
                    `Restore snapshot ${id} onto ${secretProjectPath}? This rewrites project files.`,
                  );
                  if (!confirmed) return;
                  setSnapshotBusy(true);
                  try {
                    const restored = await restoreSnapshot(id, secretProjectPath);
                    notify(`Restored ${restored} files from snapshot ${id}.`);
                  } catch (err) {
                    notify(`Restore failed: ${String(err)}`);
                  } finally {
                    setSnapshotBusy(false);
                  }
                }}
              />
            )}

            {activeTab === "worktrees" && (
              <WorktreeStudioTab
                worktrees={worktrees}
                preview={worktreePreview}
                overlap={worktreeOverlap}
                busy={worktreeBusy}
                name={worktreeName}
                baseBranch={worktreeBase}
                copyFiles={worktreeCopyFiles}
                launchTool={worktreeLaunchTool}
                onNameChange={setWorktreeName}
                onBaseBranchChange={setWorktreeBase}
                onCopyFilesChange={setWorktreeCopyFiles}
                onLaunchToolChange={setWorktreeLaunchTool}
                onRefresh={async () => {
                  setWorktreeBusy(true);
                  try {
                    const [listed, warning] = await Promise.all([
                      listWorktrees(secretProjectPath),
                      worktreeOverlapWarning(secretProjectPath),
                    ]);
                    setWorktrees(listed);
                    setWorktreeOverlap(warning);
                  } catch (err) {
                    notify(`Worktree list failed: ${String(err)}`);
                  } finally {
                    setWorktreeBusy(false);
                  }
                }}
                onPreviewCreate={async () => {
                  setWorktreeBusy(true);
                  try {
                    setWorktreePreview(
                      await previewWorktree(
                        secretProjectPath,
                        worktreeName,
                        worktreeBase,
                        worktreeCopyFiles.split(",").map((item) => item.trim()).filter(Boolean),
                      ),
                    );
                    notify("Worktree preview ready. No worktree was created.");
                  } catch (err) {
                    notify(`Worktree preview failed: ${String(err)}`);
                  } finally {
                    setWorktreeBusy(false);
                  }
                }}
                onCreate={async () => {
                  const confirmed = window.confirm(
                    `Create worktree ${worktreeName} on branch unclog/${worktreeName} from ${worktreeBase}?`,
                  );
                  if (!confirmed) return;
                  setWorktreeBusy(true);
                  try {
                    await createWorktree(
                      secretProjectPath,
                      worktreeName,
                      worktreeBase,
                      worktreeCopyFiles.split(",").map((item) => item.trim()).filter(Boolean),
                    );
                    setWorktrees(await listWorktrees(secretProjectPath));
                    notify("Worktree created.");
                  } catch (err) {
                    notify(`Worktree create failed: ${String(err)}`);
                  } finally {
                    setWorktreeBusy(false);
                  }
                }}
                onPreviewMerge={async () => {
                  setWorktreeBusy(true);
                  try {
                    setWorktreePreview(await previewWorktreeMerge(secretProjectPath, worktreeName));
                  } catch (err) {
                    notify(`Merge preview failed: ${String(err)}`);
                  } finally {
                    setWorktreeBusy(false);
                  }
                }}
                onMerge={async () => {
                  if (!worktreePreview) {
                    notify("Preview merge before merging.");
                    return;
                  }
                  const confirmed = window.confirm(`Merge unclog/${worktreeName} back into the project?`);
                  if (!confirmed) return;
                  setWorktreeBusy(true);
                  try {
                    notify(await mergeWorktree(secretProjectPath, worktreeName));
                  } catch (err) {
                    notify(`Merge stopped: ${String(err)}`);
                  } finally {
                    setWorktreeBusy(false);
                  }
                }}
                onPreviewDiscard={async () => {
                  setWorktreeBusy(true);
                  try {
                    setWorktreePreview(await previewWorktreeDiscard(secretProjectPath, worktreeName));
                  } catch (err) {
                    notify(`Discard preview failed: ${String(err)}`);
                  } finally {
                    setWorktreeBusy(false);
                  }
                }}
                onDiscard={async () => {
                  if (!worktreePreview) {
                    notify("Preview discard before removing a worktree.");
                    return;
                  }
                  const confirmed = window.confirm(`Discard worktree ${worktreeName}?`);
                  if (!confirmed) return;
                  setWorktreeBusy(true);
                  try {
                    notify(await discardWorktree(secretProjectPath, worktreeName));
                    setWorktrees(await listWorktrees(secretProjectPath));
                  } catch (err) {
                    notify(`Discard failed: ${String(err)}`);
                  } finally {
                    setWorktreeBusy(false);
                  }
                }}
                onLaunch={async (path) => {
                  try {
                    notify(await launchWorktree(path, worktreeLaunchTool));
                  } catch (err) {
                    notify(`Launch failed: ${String(err)}`);
                  }
                }}
              />
            )}

            {activeTab === "rulesync" && (
              <RuleSyncTab
                syncPreview={syncPreview}
                busy={rulesBusy}
                master={rulesMaster}
                ignoreMaster={rulesIgnoreMaster}
                gitExclude={rulesGitExclude}
                syncSkills={rulesSyncSkills}
                onMasterChange={setRulesMaster}
                onIgnoreMasterChange={setRulesIgnoreMaster}
                onGitExcludeChange={setRulesGitExclude}
                onSyncSkillsChange={setRulesSyncSkills}
                onPreviewSync={async () => {
                  setRulesBusy(true);
                  try {
                    setSyncPreview(
                      await previewRulesSync(
                        secretProjectPath,
                        rulesMaster,
                        rulesIgnoreMaster,
                        rulesGitExclude,
                        rulesSyncSkills,
                      ),
                    );
                    notify("Rules sync preview ready. No files were changed.");
                  } catch (err) {
                    notify(`Rules sync preview failed: ${String(err)}`);
                  } finally {
                    setRulesBusy(false);
                  }
                }}
                onApplySync={async () => {
                  const confirmed = window.confirm(
                    `Write managed rules and ignore files into ${secretProjectPath}?`,
                  );
                  if (!confirmed) return;
                  setRulesBusy(true);
                  try {
                    const written = await applyRulesSync(
                      secretProjectPath,
                      rulesMaster,
                      rulesIgnoreMaster,
                      rulesGitExclude,
                      rulesSyncSkills,
                    );
                    notify(`Updated ${written.length} rule files.`);
                  } catch (err) {
                    notify(`Rules sync failed: ${String(err)}`);
                  } finally {
                    setRulesBusy(false);
                  }
                }}
              />
            )}

            {activeTab === "settings" && (
              <SettingsRulesTab
                rulesBundle={rulesBundle}
                rulesVersion={report?.rules_version ?? "2026.12.21-beta.1"}
                onRefreshRules={refreshRules}
                onExportDiagnostics={exportDiagnosticLog}
                dataDir={dataDir}
              />
            )}
          </main>
        </div>
      </div>

      <footer className="flex flex-wrap items-center justify-between gap-2 border-t border-line bg-canvas px-4 py-2 text-xs text-mute">
        <div>
          Rules {report?.rules_version ?? "loading"} · Local only · Telemetry off
        </div>
        <div className="flex items-center gap-4">
          <span>{activeQuarantine} in quarantine</span>
          <button
            type="button"
            onClick={() => {
              void openExternalUrl("https://github.com/nAItiklearn/unclog/issues").catch(() => {
                window.open("https://github.com/nAItiklearn/unclog/issues", "_blank", "noreferrer");
              });
            }}
            className="text-ink underline decoration-line underline-offset-4 hover:text-mute"
          >
            Report a changed path
          </button>
        </div>
      </footer>

      {toast && (
        <div className="fixed bottom-10 right-5 z-50 max-w-md rounded-md border border-line bg-panel px-3.5 py-2 text-sm text-ink">
          {toast}
        </div>
      )}

      {dryRunPreview && (
        <DryRunCleanupModal
          result={dryRunPreview}
          hasAmber={selectedItems.some((i) => i.tier === "amber")}
          executing={executingCleanup}
          onClose={() => setDryRunPreview(null)}
          onConfirmExecute={handleConfirmCleanup}
        />
      )}

      {relocationPlan && (
        <RelocationPreviewModal
          plan={relocationPlan}
          executing={executingRelocation}
          onClose={() => {
            setRelocationPlan(null);
            setPendingRelocationReq(null);
          }}
          onConfirmExecute={handleConfirmRelocation}
        />
      )}
    </div>
  );
}
