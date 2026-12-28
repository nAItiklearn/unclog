import { useState } from "react";
import type { McpProfile, TokenTaxReport } from "../types";

interface TokenTaxTabProps {
  report: TokenTaxReport | null;
  profiles: McpProfile[];
  scanning: boolean;
  projectPath: string;
  previewLines: string[];
  onProjectPathChange: (value: string) => void;
  onScan: () => Promise<void>;
  onSaveProfile: (name: string, disabledServers: string[]) => Promise<void>;
  onPreviewProfile: (name: string) => Promise<void>;
  onApplyProfile: (name: string) => Promise<void>;
  onRollbackProfile: () => Promise<void>;
}

export function TokenTaxTab({
  report,
  profiles,
  scanning,
  projectPath,
  previewLines,
  onProjectPathChange,
  onScan,
  onSaveProfile,
  onPreviewProfile,
  onApplyProfile,
  onRollbackProfile,
}: TokenTaxTabProps) {
  const [profileName, setProfileName] = useState("Lean Coding");
  const enabledServers = (report?.items ?? [])
    .filter((item) => item.kind === "mcp_server" && item.enabled)
    .map((item) => item.name);
  const uniqueServers = [...new Set(enabledServers)];

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-ink">Hidden Token Tax X Ray</h1>
        <p className="mt-1 text-sm text-mute">
          Local estimate of MCP configs and rules files that ride along on every prompt. Token counts
          use a local cl100k tokenizer and never leave this machine.
        </p>
      </div>

      <div className="flex flex-wrap items-end gap-3">
        <label className="flex min-w-[280px] flex-1 flex-col gap-1 text-sm text-mute">
          Project folder
          <input
            type="text"
            value={projectPath}
            onChange={(e) => onProjectPathChange(e.target.value)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
          />
        </label>
        <button
          type="button"
          onClick={() => void onScan()}
          disabled={scanning}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          {scanning ? "Measuring tax" : "Measure token tax"}
        </button>
      </div>

      {!report && (
        <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
          Run a scan to measure local MCP and rules files.
        </div>
      )}

      {report && (
        <>
          <div className="grid gap-3 sm:grid-cols-3">
            <div className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-xs text-faint">Silent tax per prompt</div>
              <div className="mt-1 text-lg text-ink">{report.total_tokens} tokens</div>
            </div>
            <div className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-xs text-faint">Share of 200k context</div>
              <div className="mt-1 text-lg text-ink">{report.context_percent_200k}%</div>
            </div>
            <div className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-xs text-faint">Missing ignore files</div>
              <div className="mt-1 text-lg text-ink">{report.missing_ignores.length}</div>
            </div>
          </div>

          <div className="overflow-hidden rounded-md border border-line">
            <table className="w-full text-left text-sm">
              <thead className="bg-muted text-xs text-faint">
                <tr>
                  <th className="px-3 py-2 font-medium">Tool</th>
                  <th className="px-3 py-2 font-medium">Item</th>
                  <th className="px-3 py-2 font-medium">Enabled</th>
                  <th className="px-3 py-2 font-medium">Tokens</th>
                </tr>
              </thead>
              <tbody>
                {report.items.map((item) => (
                  <tr key={`${item.tool}-${item.path}-${item.name}`} className="border-t border-line">
                    <td className="px-3 py-2 text-ink">{item.tool}</td>
                    <td className="px-3 py-2 text-mute">
                      {item.name}
                      <div className="text-xs text-faint">{item.path}</div>
                    </td>
                    <td className="px-3 py-2 text-mute">{item.enabled ? "Yes" : "No"}</td>
                    <td className="px-3 py-2 text-ink">{item.estimated_tokens}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {report.missing_ignores.length > 0 && (
            <div className="rounded-md border border-line bg-review-soft px-3.5 py-2 text-sm text-review">
              Missing ignore files: {report.missing_ignores.join(", ")}
            </div>
          )}
        </>
      )}

      <div className="rounded-md border border-line bg-panel px-3.5 py-3">
        <div className="text-sm font-medium text-ink">MCP profiles</div>
        <p className="mt-1 text-sm text-mute">
          Save a named profile locally on D:. Applying a profile only shows a preview until you confirm.
        </p>
        <div className="mt-3 flex flex-wrap items-end gap-3">
          <label className="flex flex-col gap-1 text-sm text-mute">
            Profile name
            <input
              type="text"
              value={profileName}
              onChange={(e) => setProfileName(e.target.value)}
              className="rounded-md border border-line bg-canvas px-2.5 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
            />
          </label>
          <button
            type="button"
            onClick={() => void onSaveProfile(profileName, uniqueServers)}
            className="rounded-md border border-line px-3 py-1.5 text-sm text-ink hover:bg-hover"
          >
            Save current enabled servers as disabled set
          </button>
        </div>
        <div className="mt-3 space-y-2">
          {profiles.length === 0 && <div className="text-sm text-mute">No saved profiles yet.</div>}
          {profiles.map((profile) => (
            <div key={profile.name} className="flex items-center justify-between gap-3 text-sm">
              <div>
                <div className="text-ink">{profile.name}</div>
                <div className="text-xs text-faint">{profile.disabled_servers.join(", ") || "none"}</div>
              </div>
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => void onPreviewProfile(profile.name)}
                  className="rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover"
                >
                  Preview apply
                </button>
                <button
                  type="button"
                  onClick={() => void onApplyProfile(profile.name)}
                  className="rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover"
                >
                  Apply profile
                </button>
              </div>
            </div>
          ))}
        </div>
        {previewLines.length > 0 && (
          <div className="mt-3 rounded-md border border-line bg-canvas px-3 py-2 text-sm text-mute">
            {previewLines.map((line) => (
              <div key={line}>{line}</div>
            ))}
            <button
              type="button"
              onClick={() => void onRollbackProfile()}
              className="mt-2 rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover"
            >
              Rollback last MCP apply
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
