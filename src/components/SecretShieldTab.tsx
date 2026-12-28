import { useState } from "react";
import type { SecretScanReport } from "../types";

interface SecretShieldTabProps {
  report: SecretScanReport | null;
  scanning: boolean;
  projectPath: string;
  previewLines: string[];
  onProjectPathChange: (value: string) => void;
  onScan: () => Promise<void>;
  onPreviewRemediation: () => Promise<void>;
  onApplyRemediation: () => Promise<void>;
  onRollbackRemediation: () => Promise<void>;
}

export function SecretShieldTab({
  report,
  scanning,
  projectPath,
  previewLines,
  onProjectPathChange,
  onScan,
  onPreviewRemediation,
  onApplyRemediation,
  onRollbackRemediation,
}: SecretShieldTabProps) {
  const [copiedId, setCopiedId] = useState<string | null>(null);

  async function copyMasked(id: string, masked: string) {
    await navigator.clipboard.writeText(masked);
    setCopiedId(id);
  }

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-ink">Secret and Key Leak Shield</h1>
        <p className="mt-1 text-sm text-mute">
          Read-only scan of local AI configs, project rules, and uncommitted Git diffs. Raw keys never
          leave this machine and never appear in the results.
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
            placeholder="Choose a project folder"
          />
        </label>
        <button
          type="button"
          onClick={() => void onScan()}
          disabled={scanning}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          {scanning ? "Scanning configs" : "Scan for secrets"}
        </button>
        <button
          type="button"
          onClick={() => void onPreviewRemediation()}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover"
        >
          Preview remediation
        </button>
        <button
          type="button"
          onClick={() => void onApplyRemediation()}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover"
        >
          Apply remediation
        </button>
        <button
          type="button"
          onClick={() => void onRollbackRemediation()}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover"
        >
          Rollback remediation
        </button>
      </div>

      {previewLines.length > 0 && (
        <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
          <div className="text-ink">Remediation preview</div>
          <ul className="mt-2 space-y-1">
            {previewLines.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </div>
      )}

      {!report && (
        <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
          Run a scan to inspect installed tool configs on this laptop.
        </div>
      )}

      {report && (
        <>
          <div className="grid gap-3 sm:grid-cols-3">
            <div className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-xs text-faint">Findings</div>
              <div className="mt-1 text-lg text-ink">{report.findings.length}</div>
            </div>
            <div className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-xs text-faint">Files scanned</div>
              <div className="mt-1 text-lg text-ink">{report.files_scanned}</div>
            </div>
            <div className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-xs text-faint">Missing tool files</div>
              <div className="mt-1 text-lg text-ink">{report.files_missing.length}</div>
            </div>
          </div>

          {report.warnings.length > 0 && (
            <div className="rounded-md border border-line bg-review-soft px-3.5 py-2 text-sm text-review">
              {report.warnings[0]}
              {report.warnings.length > 1 ? ` (+${report.warnings.length - 1} more)` : ""}
            </div>
          )}

          {report.findings.length === 0 ? (
            <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
              No known provider keys were found in the scanned files.
            </div>
          ) : (
            <div className="overflow-hidden rounded-md border border-line">
              <table className="w-full text-left text-sm">
                <thead className="bg-muted text-xs text-faint">
                  <tr>
                    <th className="px-3 py-2 font-medium">Tool</th>
                    <th className="px-3 py-2 font-medium">Provider</th>
                    <th className="px-3 py-2 font-medium">Location</th>
                    <th className="px-3 py-2 font-medium">Masked</th>
                    <th className="px-3 py-2 font-medium">Action</th>
                  </tr>
                </thead>
                <tbody>
                  {report.findings.map((finding) => (
                    <tr key={finding.id} className="border-t border-line">
                      <td className="px-3 py-2 text-ink">{finding.tool}</td>
                      <td className="px-3 py-2 text-mute">{finding.provider}</td>
                      <td className="px-3 py-2 text-mute">
                        {finding.path}:{finding.line}
                      </td>
                      <td className="px-3 py-2 font-mono text-ink">{finding.masked}</td>
                      <td className="px-3 py-2">
                        <button
                          type="button"
                          onClick={() => void copyMasked(finding.id, finding.masked)}
                          className="rounded-md border border-line px-2 py-1 text-xs text-ink hover:bg-hover"
                        >
                          {copiedId === finding.id ? "Copied mask" : "Copy mask"}
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}

          {report.files_missing.length > 0 && (
            <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
              <div className="text-ink">Tools or files not present on this laptop</div>
              <ul className="mt-2 space-y-1">
                {report.files_missing.map((path) => (
                  <li key={path}>{path}</li>
                ))}
              </ul>
            </div>
          )}
        </>
      )}
    </div>
  );
}
