import type { SyncPreview } from "../types";

interface RuleSyncTabProps {
  syncPreview: SyncPreview[];
  busy: boolean;
  master: string;
  ignoreMaster: string;
  gitExclude: boolean;
  syncSkills: boolean;
  onMasterChange: (value: string) => void;
  onIgnoreMasterChange: (value: string) => void;
  onGitExcludeChange: (value: boolean) => void;
  onSyncSkillsChange: (value: boolean) => void;
  onPreviewSync: () => Promise<void>;
  onApplySync: () => Promise<void>;
}

export function RuleSyncTab({
  syncPreview,
  busy,
  master,
  ignoreMaster,
  gitExclude,
  syncSkills,
  onMasterChange,
  onIgnoreMasterChange,
  onGitExcludeChange,
  onSyncSkillsChange,
  onPreviewSync,
  onApplySync,
}: RuleSyncTabProps) {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-ink">Rules, Skills, and Ignore Sync</h1>
        <p className="mt-1 text-sm text-mute">
          Pick a master file and preview the full diff into tool rules, Claude Read deny rules,
          ignore files, and skill folders. Apply writes only after you confirm.
        </p>
      </div>
      <div className="flex flex-wrap gap-3">
        <label className="flex flex-col gap-1 text-sm text-mute">
          Master file
          <select
            value={master}
            onChange={(e) => onMasterChange(e.target.value)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink"
          >
            <option value="AGENTS.md">AGENTS.md</option>
            <option value="CLAUDE.md">CLAUDE.md</option>
            <option value="GEMINI.md">GEMINI.md</option>
          </select>
        </label>
        <label className="flex flex-col gap-1 text-sm text-mute">
          Master ignore
          <select
            value={ignoreMaster}
            onChange={(e) => onIgnoreMasterChange(e.target.value)}
            className="rounded-md border border-line bg-panel px-2.5 py-1.5 text-sm text-ink"
          >
            <option value=".cursorignore">.cursorignore</option>
            <option value=".gitignore">.gitignore</option>
            <option value="">Default ignore list</option>
          </select>
        </label>
        <label className="flex items-center gap-2 text-sm text-mute">
          <input type="checkbox" checked={gitExclude} onChange={(e) => onGitExcludeChange(e.target.checked)} />
          Also write .git/info/exclude
        </label>
        <label className="flex items-center gap-2 text-sm text-mute">
          <input type="checkbox" checked={syncSkills} onChange={(e) => onSyncSkillsChange(e.target.checked)} />
          Sync skill folders
        </label>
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
          disabled={busy || syncPreview.length === 0}
          className="rounded-md border border-line bg-panel px-3 py-1.5 text-sm text-ink hover:bg-hover disabled:text-faint"
        >
          Apply rules sync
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
    </div>
  );
}
