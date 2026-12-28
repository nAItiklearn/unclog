import { useState } from "react";
import type { CompressPreview, DetectedItem, DriveInfo, RelocationRequest, WslDistroInfo } from "../types";
import { formatBytes } from "../lib/format";

interface WslRelocatorTabProps {
  drives: DriveInfo[];
  items: DetectedItem[];
  singleDriveMode: boolean;
  wslDistros: WslDistroInfo[];
  onRequestPlan: (request: RelocationRequest) => Promise<void>;
  onDiscardRollback: (envVar: string) => Promise<void>;
  wslConfigText: string | null;
  wslRamText: string | null;
  onReadWslConfig: () => Promise<void>;
  onReadWslRam: () => Promise<void>;
  dataDir: string;
  wslMemory: string;
  wslProcessors: string;
  wslPreview: string | null;
  coldPreview: string[];
  onWslMemoryChange: (value: string) => void;
  onWslProcessorsChange: (value: string) => void;
  onPreviewWslConfig: () => Promise<void>;
  onApplyWslConfig: () => Promise<void>;
  onPreviewCold: () => Promise<void>;
  onApplyCold: () => Promise<void>;
  compressPath: string;
  compressPreview: CompressPreview | null;
  onCompressPathChange: (path: string) => void;
  onPreviewCompress: () => Promise<void>;
  onApplyCompress: () => Promise<void>;
  onUndoCompress: () => Promise<void>;
}

const TIER1_ENV_TARGETS = [
  {
    id: "ollama",
    name: "Ollama Local Models",
    envVar: "OLLAMA_MODELS",
    defaultPath: "%USERPROFILE%\\.ollama\\models",
    note: "Official environment variable move. No junctions.",
  },
  {
    id: "cargo",
    name: "Rust Cargo Home",
    envVar: "CARGO_HOME",
    defaultPath: "%USERPROFILE%\\.cargo",
    note: "Moves crate registry and git checkouts natively.",
  },
  {
    id: "huggingface",
    name: "HuggingFace Hub Cache",
    envVar: "HF_HOME",
    defaultPath: "%USERPROFILE%\\.cache\\huggingface",
    note: "Redirects multi-GB model caches through HF_HOME.",
  },
  {
    id: "claude",
    name: "Claude Code Config",
    envVar: "CLAUDE_CONFIG_DIR",
    defaultPath: "%USERPROFILE%\\.claude",
    note: "Sensitive transcripts: check BitLocker before moving.",
  },
] as const;

export function WslRelocatorTab({
  drives,
  items,
  singleDriveMode,
  wslDistros,
  onRequestPlan,
  onDiscardRollback,
  wslConfigText,
  wslRamText,
  onReadWslConfig,
  onReadWslRam,
  dataDir,
  wslMemory,
  wslProcessors,
  wslPreview,
  coldPreview,
  onWslMemoryChange,
  onWslProcessorsChange,
  onPreviewWslConfig,
  onApplyWslConfig,
  onPreviewCold,
  onApplyCold,
  compressPath,
  compressPreview,
  onCompressPathChange,
  onPreviewCompress,
  onApplyCompress,
  onUndoCompress,
}: WslRelocatorTabProps) {
  const secondaryDrives = drives.filter((d) => d.is_fixed && d.is_ntfs && !d.is_system_drive);
  const [selectedDrive, setSelectedDrive] = useState<string>(
    secondaryDrives[0]?.drive_letter ?? "D:"
  );

  const systemDrive = drives.find((d) => d.is_system_drive);
  const activeDestDrive = secondaryDrives.find((d) => d.drive_letter === selectedDrive);
  const showBitLockerWarning =
    !singleDriveMode &&
    systemDrive?.bitlocker_status === "encrypted" &&
    activeDestDrive !== undefined &&
    activeDestDrive.bitlocker_status !== "encrypted";

  return (
    <div className="space-y-6">
      {showBitLockerWarning && (
        <div className="rounded-md border border-line bg-review-soft px-4 py-3 text-sm text-review">
          C: is encrypted while {activeDestDrive.drive_letter} is not confirmed encrypted. Moving
          model and package caches is safer; confirm explicitly before relocating sensitive transcripts.
        </div>
      )}

      <section className="rounded-md border border-line bg-panel">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-4 py-2.5 text-sm">
          <span className="font-semibold text-ink">WSL2 virtual disks</span>
          {!singleDriveMode && secondaryDrives.length > 0 && (
            <div className="flex items-center gap-2">
              <span className="text-mute">Destination</span>
              <select
                value={selectedDrive}
                onChange={(e) => setSelectedDrive(e.target.value)}
                className="rounded-md border border-line bg-canvas px-2 py-1 text-sm text-ink focus:border-mute focus:outline-none"
              >
                {secondaryDrives.map((d) => (
                  <option key={d.drive_letter} value={d.drive_letter}>
                    {d.drive_letter} ({formatBytes(d.free_bytes)} free, NTFS)
                  </option>
                ))}
              </select>
            </div>
          )}
        </div>

        <div className="divide-y divide-line">
          {wslDistros.length === 0 ? (
            <div className="px-4 py-6 text-sm text-mute">
              No WSL2 distributions with ext4.vhdx were detected.
            </div>
          ) : (
            wslDistros.map((distro) => (
              <div
                key={distro.name}
                className="flex flex-wrap items-center justify-between gap-4 px-4 py-3 text-sm"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="font-semibold text-ink">{distro.name}</span>
                    <span className="rounded bg-muted px-1.5 py-0.5 text-xs text-mute">
                      WSL {distro.version} · {distro.drive_letter}
                    </span>
                  </div>
                  <div className="mt-1 truncate font-mono text-xs text-faint">{distro.vhdx_path}</div>
                  <div className="mt-1 text-xs text-mute">{distro.compact_note}</div>
                  <div className="mt-1 text-xs tabular-nums text-mute">
                    {formatBytes(distro.current_size_bytes)} on disk
                    {distro.reclaimable_estimate_bytes > 0 ? (
                      <>
                        , about{" "}
                        <span className="text-safe">
                          {formatBytes(distro.reclaimable_estimate_bytes)}
                        </span>{" "}
                        compactable
                      </>
                    ) : (
                      <span> · compactable estimate unknown</span>
                    )}
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      onRequestPlan({
                        kind: "wsl_compact",
                        target_id: distro.name,
                        env_var: null,
                        distro_name: distro.name,
                        destination_drive: null,
                        allow_unprotected_destination: false,
                        dry_run: true,
                      })
                    }
                    className="rounded-md bg-safe px-3 py-1.5 text-sm font-medium text-accent-ink hover:opacity-90"
                  >
                    Compact VHDX
                  </button>

                  {!singleDriveMode && secondaryDrives.length > 0 && (
                    <button
                      type="button"
                      onClick={() =>
                        onRequestPlan({
                          kind: "wsl_move",
                          target_id: distro.name,
                          env_var: null,
                          distro_name: distro.name,
                          destination_drive: selectedDrive,
                          allow_unprotected_destination: false,
                          dry_run: true,
                        })
                      }
                      className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover"
                    >
                      Move to {selectedDrive}
                    </button>
                  )}
                </div>
              </div>
            ))
          )}
        </div>
      </section>

      {singleDriveMode ? (
        <section className="rounded-md border border-line bg-panel p-4 text-sm">
          <div className="flex items-center justify-between gap-2">
            <span className="font-semibold text-ink">Single-drive mode</span>
            <span className="text-xs text-mute">Only C: detected</span>
          </div>
          <p className="mt-2 leading-relaxed text-mute">
            No secondary fixed NTFS volume was found. Use WSL2 VHDX compaction above and 14-day
            quarantine compression for cold transcripts.
          </p>
          <button
            type="button"
            onClick={() =>
              onRequestPlan({
                kind: "cold_compress",
                target_id: "cold-transcripts",
                env_var: null,
                distro_name: null,
                destination_drive: null,
                allow_unprotected_destination: false,
                dry_run: true,
              })
            }
            className="mt-3 rounded-md border border-line bg-canvas px-3 py-1.5 text-ink hover:bg-hover"
          >
            Preview cold compression
          </button>
        </section>
      ) : (
        <section className="rounded-md border border-line bg-panel">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-4 py-2.5 text-sm">
            <span className="font-semibold text-ink">Native environment-variable moves</span>
            <span className="text-xs text-faint">Verified copy, rollback journal, no junctions</span>
          </div>

          <div className="divide-y divide-line">
            {TIER1_ENV_TARGETS.map((target) => {
              const liveBytes = items
                .filter((item) => item.native_env_var === target.envVar)
                .reduce((sum, item) => sum + item.size_bytes, 0);
              return (
                <div
                  key={target.id}
                  className="flex flex-wrap items-center justify-between gap-4 px-4 py-3 text-sm"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-semibold text-ink">{target.name}</span>
                      <span className="rounded bg-muted px-1.5 py-0.5 font-mono text-xs text-mute">
                        {target.envVar}
                      </span>
                      <span className="tabular-nums text-xs text-safe">
                        {liveBytes > 0 ? formatBytes(liveBytes) : "Not detected"}
                      </span>
                    </div>
                    <div className="mt-1 font-mono text-xs text-faint">
                      {target.defaultPath} → {dataDir || `${selectedDrive} data folder`}\{target.id}
                    </div>
                    <div className="mt-0.5 text-xs text-mute">{target.note}</div>
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      type="button"
                      onClick={() =>
                        onRequestPlan({
                          kind: "native_env_var",
                          target_id: target.id,
                          env_var: target.envVar,
                          distro_name: null,
                          destination_drive: selectedDrive,
                          allow_unprotected_destination: false,
                          dry_run: true,
                        })
                      }
                      className="rounded-md border border-line bg-canvas px-3 py-1.5 text-ink hover:bg-hover"
                    >
                      Preview move to {selectedDrive}
                    </button>
                    <button
                      type="button"
                      onClick={() => void onDiscardRollback(target.envVar)}
                      className="rounded-md border border-line bg-canvas px-3 py-1.5 text-ink hover:bg-hover"
                    >
                      Delete C: rollback copy
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}

      <section className="rounded-md border border-line bg-panel px-3.5 py-3">
        <div className="flex items-center justify-between gap-3">
          <div>
            <div className="text-sm font-medium text-ink">WSL RAM</div>
            <div className="text-xs text-mute">Live vmmemWSL memory readout. No WSL commands are run.</div>
          </div>
          <button
            type="button"
            onClick={() => void onReadWslRam()}
            className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover"
          >
            Read WSL RAM
          </button>
        </div>
        {wslRamText && <div className="mt-3 text-sm text-mute">{wslRamText}</div>}
      </section>

      <section className="rounded-md border border-line bg-panel px-3.5 py-3">
        <div className="flex items-center justify-between gap-3">
          <div>
            <div className="text-sm font-medium text-ink">.wslconfig</div>
            <div className="text-xs text-mute">Preview and edit memory and processors. Unknown keys stay in place.</div>
          </div>
          <button
            type="button"
            onClick={() => void onReadWslConfig()}
            className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover"
          >
            Read .wslconfig
          </button>
        </div>
        {wslConfigText && (
          <pre className="mt-3 whitespace-pre-wrap text-xs text-mute">{wslConfigText}</pre>
        )}
        <div className="mt-3 flex flex-wrap items-end gap-3">
          <label className="flex flex-col gap-1 text-sm text-mute">
            memory
            <input value={wslMemory} onChange={(e) => onWslMemoryChange(e.target.value)} className="rounded-md border border-line bg-canvas px-2.5 py-1.5 text-sm text-ink" />
          </label>
          <label className="flex flex-col gap-1 text-sm text-mute">
            processors
            <input value={wslProcessors} onChange={(e) => onWslProcessorsChange(e.target.value)} className="rounded-md border border-line bg-canvas px-2.5 py-1.5 text-sm text-ink" />
          </label>
          <button type="button" onClick={() => void onPreviewWslConfig()} className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover">
            Preview .wslconfig
          </button>
          <button type="button" onClick={() => void onApplyWslConfig()} className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover">
            Apply .wslconfig
          </button>
        </div>
        {wslPreview && <pre className="mt-3 whitespace-pre-wrap text-xs text-mute">{wslPreview}</pre>}
      </section>

      <section className="rounded-md border border-line bg-panel px-3.5 py-3">
        <div className="text-sm font-medium text-ink">Cold transcript compression</div>
        <p className="mt-1 text-xs text-mute">
          Preview lists transcripts older than 30 days. Apply compresses them into the Unclog data folder after confirmation.
        </p>
        <div className="mt-3 flex flex-wrap gap-2">
          <button type="button" onClick={() => void onPreviewCold()} className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover">
            Preview cold compression
          </button>
          <button type="button" onClick={() => void onApplyCold()} className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover">
            Compress previewed transcripts
          </button>
        </div>
        {coldPreview.map((line) => (
          <div key={line} className="mt-2 text-xs text-mute">{line}</div>
        ))}
      </section>

      <section className="rounded-md border border-line bg-panel px-3.5 py-3">
        <div className="text-sm font-medium text-ink">NTFS LZX compression</div>
        <p className="mt-1 text-xs text-mute">
          Preview measures the folder first. compact runs only after you confirm. Undo restores
          uncompressed files.
        </p>
        <label className="mt-3 flex flex-col gap-1 text-sm text-mute">
          Folder
          <input
            type="text"
            value={compressPath}
            onChange={(e) => onCompressPathChange(e.target.value)}
            placeholder="Choose an NTFS folder"
            className="rounded-md border border-line bg-canvas px-2.5 py-1.5 text-sm text-ink focus:border-mute focus:outline-none"
          />
        </label>
        <div className="mt-3 flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void onPreviewCompress()}
            className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover"
          >
            Preview compression
          </button>
          <button
            type="button"
            onClick={() => void onApplyCompress()}
            className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover"
          >
            Compress previewed folder
          </button>
          <button
            type="button"
            onClick={() => void onUndoCompress()}
            className="rounded-md border border-line bg-canvas px-3 py-1.5 text-sm text-ink hover:bg-hover"
          >
            Undo compression
          </button>
        </div>
        {compressPreview && (
          <div className="mt-3 text-sm text-mute">
            {compressPreview.path} · {compressPreview.bytes} bytes
            <div>{compressPreview.command_preview}</div>
          </div>
        )}
      </section>
    </div>
  );
}
