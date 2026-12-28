import { useEffect } from "react";
import type { QuotaBurnReport } from "../types";

interface QuotaRadarTabProps {
  report: QuotaBurnReport | null;
  scanning: boolean;
  onScan: () => Promise<void>;
}

export function QuotaRadarTab({ report, scanning, onScan }: QuotaRadarTabProps) {
  useEffect(() => {
    void onScan();
    const timer = window.setInterval(() => {
      void onScan();
    }, 8000);
    return () => window.clearInterval(timer);
  }, [onScan]);

  useEffect(() => {
    if (!report || report.loop_alerts.length === 0) return;
    if (typeof Notification === "undefined") return;
    if (Notification.permission === "granted") {
      new Notification("Unclog runaway loop", { body: report.loop_alerts[0] });
    } else if (Notification.permission !== "denied") {
      void Notification.requestPermission();
    }
  }, [report]);

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-ink">5 Hour Quota Burn Radar</h1>
        <p className="mt-1 text-sm text-mute">
          Reads local Codex, Claude Code, OpenCode, Cursor, and VS Code logs from the last 5 hours.
          Numbers are measured local log volume, not provider billing. This tab refreshes every 8
          seconds while it is open.
        </p>
      </div>
      <button
        type="button"
        onClick={() => void onScan()}
        disabled={scanning}
        className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
      >
        {scanning ? "Reading local logs" : "Scan 5 hour burn"}
      </button>
      {report && (
        <>
          <div className="grid gap-3 sm:grid-cols-3">
            <div className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-xs text-faint">Events</div>
              <div className="mt-1 text-lg text-ink">{report.events}</div>
            </div>
            <div className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-xs text-faint">Estimated tokens</div>
              <div className="mt-1 text-lg text-ink">{report.estimated_tokens}</div>
            </div>
            <div className="rounded-md border border-line bg-panel px-3.5 py-3">
              <div className="text-xs text-faint">Hottest tool</div>
              <div className="mt-1 text-lg text-ink">{report.hottest_tool}</div>
            </div>
          </div>
          {report.loop_alerts.length === 0 ? (
            <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
              No runaway loop signatures in the last 5 hours.
            </div>
          ) : (
            <div className="rounded-md border border-line bg-review-soft px-3.5 py-3 text-sm text-review">
              {report.loop_alerts.map((alert) => (
                <div key={alert}>{alert}</div>
              ))}
            </div>
          )}
          {report.token_killers.length > 0 && (
            <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
              {report.token_killers.map((item) => (
                <div key={item}>{item}</div>
              ))}
            </div>
          )}
          {report.warnings.map((warning) => (
            <div key={warning} className="text-sm text-mute">
              {warning}
            </div>
          ))}
        </>
      )}
    </div>
  );
}
