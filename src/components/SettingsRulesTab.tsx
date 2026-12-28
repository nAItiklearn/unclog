import { useState } from "react";
import type { DiagnosticExportResult, RulesBundle, RulesRefreshResult } from "../types";

interface SettingsRulesTabProps {
  rulesBundle: RulesBundle | null;
  rulesVersion: string;
  onRefreshRules: () => Promise<RulesRefreshResult>;
  onExportDiagnostics: () => Promise<DiagnosticExportResult>;
  dataDir: string;
}

export function SettingsRulesTab({
  rulesBundle,
  rulesVersion,
  onRefreshRules,
  onExportDiagnostics,
  dataDir,
}: SettingsRulesTabProps) {
  const [refreshing, setRefreshing] = useState(false);
  const [refreshMessage, setRefreshMessage] = useState<string | null>(null);
  const [diagnostic, setDiagnostic] = useState<DiagnosticExportResult | null>(null);
  const [copied, setCopied] = useState(false);

  async function handleRefresh() {
    setRefreshing(true);
    try {
      const res = await onRefreshRules();
      setRefreshMessage(`${res.message} (v${res.current_version})`);
    } finally {
      setRefreshing(false);
    }
  }

  async function handleExport() {
    const res = await onExportDiagnostics();
    setDiagnostic(res);
    setCopied(false);
  }

  async function handleCopy() {
    if (!diagnostic) return;
    await navigator.clipboard.writeText(diagnostic.redacted_log);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }

  return (
    <div className="space-y-6 text-sm">
      <section className="rounded-md border border-line bg-panel p-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <div className="font-semibold text-ink">Rules manifest</div>
            <p className="mt-1 text-mute">
              Open-source rule definitions for Windows AI coding agents. Refresh reloads the bundled
              local manifest. Unclog does not download rules.
            </p>
            <div className="mt-3 flex flex-wrap gap-4 text-xs text-mute">
              <span>
                Version <strong className="text-safe">{rulesVersion}</strong>
              </span>
              <span>Schema v{rulesBundle?.schema_version ?? 2}</span>
              <span>Key {rulesBundle?.public_key_id ?? "unclog-ed25519-v1"}</span>
              <span>{rulesBundle?.agents.length || 16} rules</span>
            </div>
          </div>

          <button
            type="button"
            disabled={refreshing}
            onClick={handleRefresh}
            className="rounded-md border border-line bg-canvas px-3 py-1.5 text-ink hover:bg-hover disabled:opacity-40"
          >
            {refreshing ? "Checking…" : "Refresh rules"}
          </button>
        </div>

        {refreshMessage && (
          <div className="mt-3 rounded-md bg-safe-soft px-3 py-2 text-xs text-safe">
            {refreshMessage}
          </div>
        )}

        {rulesBundle && rulesBundle.agents.length > 0 && (
          <div className="mt-4 divide-y divide-line rounded-md border border-line bg-canvas">
            {rulesBundle.agents.map((agent) => (
              <div key={agent.id} className="flex flex-wrap items-center justify-between gap-2 px-3 py-2">
                <div>
                  <div className="font-semibold text-ink">{agent.name}</div>
                  <div className="mt-0.5 font-mono text-xs text-faint">{agent.roots.join(" · ")}</div>
                </div>
                <div className="text-xs text-mute">
                  {agent.safe_paths.length} safe · {agent.review_paths.length} review ·{" "}
                  {agent.protected_paths.length} protected
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="grid grid-cols-1 gap-3 md:grid-cols-2">
        <div className="rounded-md border border-line bg-panel p-4">
          <div className="text-xs text-safe">Free beta · v0.1</div>
          <p className="mt-1.5 leading-relaxed text-mute">
            Scanning, safe cache cleanup, 14-day quarantine, WSL2 compaction, and native
            environment-variable moves are unlocked for beta testing.
          </p>
        </div>
        <div className="rounded-md border border-line bg-panel p-4">
          <div className="text-xs text-ink">Telemetry off</div>
          <p className="mt-1.5 leading-relaxed text-mute">
            Everything stays on this PC. Diagnostic exports automatically redact your Windows
            username.
          </p>
        </div>
      </section>

      <section className="rounded-md border border-line bg-panel p-4">
        <div className="font-semibold text-ink">Unclog data folder</div>
        <p className="mt-1 text-mute">
          Snapshots, session index, MCP profiles, backups, and quarantine stay in this folder.
        </p>
        <div className="mt-2 font-mono text-xs text-faint">{dataDir || "Loading…"}</div>
      </section>

      <section className="rounded-md border border-line bg-panel p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="font-semibold text-ink">Diagnostic log</div>
            <p className="mt-1 text-mute">
              Replaces your user profile path and Windows username before export.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleExport}
              className="rounded-md border border-line bg-canvas px-3 py-1.5 text-ink hover:bg-hover"
            >
              Generate log
            </button>
            {diagnostic && (
              <button
                type="button"
                onClick={handleCopy}
                className="rounded-md bg-safe px-3 py-1.5 text-accent-ink"
              >
                {copied ? "Copied" : "Copy"}
              </button>
            )}
          </div>
        </div>

        {diagnostic && (
          <pre className="mt-3 max-h-60 overflow-auto rounded-md border border-line bg-canvas p-3 font-mono text-xs leading-relaxed text-mute">
            {diagnostic.redacted_log}
          </pre>
        )}
      </section>
    </div>
  );
}
