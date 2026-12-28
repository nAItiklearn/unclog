import type { CompressPreview, SyncPreview } from "../types";

interface RuleSyncTabProps {
  syncPreview: SyncPreview[];
  compressPreview: CompressPreview | null;
  busy: boolean;
  onPreviewSync: () => Promise<void>;
  onApplySync: () => Promise<void>;
  onPreviewCompress: () => Promise<void>;
  onApplyCompress: () => Promise<void>;
}

export function RuleSyncTab({
  syncPreview,
  compressPreview,
  busy,
  onPreviewSync,
  onApplySync,
  onPreviewCompress,
  onApplyCompress,
}: RuleSyncTabProps) {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-ink">Rules, Skills, Ignore Sync and Compression</h1>
        <p className="mt-1 text-sm text-mute">
          One-way preview from AGENTS.md into tool rules and ignore files. Compression preview never
          runs compact until you confirm.
        </p>
      </div>
      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          onClick={() => void onPreviewSync()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Preview rules sync
        </button>
        <button
          type="button"
          onClick={() => void onApplySync()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Apply rules sync
        </button>
        <button
          type="button"
          onClick={() => void onPreviewCompress()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Preview LZX compression
        </button>
        <button
          type="button"
          onClick={() => void onApplyCompress()}
          disabled={busy}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Compress previewed folder
        </button>
      </div>
      {syncPreview.map((item) => (
        <div key={item.target} className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm">
          <div className="text-ink">
            {item.action} {item.target}
          </div>
          <pre className="mt-2 whitespace-pre-wrap text-xs text-mute">{item.preview}</pre>
        </div>
      ))}
      {compressPreview && (
        <div className="rounded-md border border-line bg-panel px-3.5 py-3 text-sm text-mute">
          {compressPreview.path} · {compressPreview.bytes} bytes
          <div>{compressPreview.command_preview}</div>
        </div>
      )}
    </div>
  );
}
