import { Check, RotateCcw, Sparkles } from "lucide-react";
import type { AgentToggleItem } from "../data/agents";
import { PixelFlower } from "./PixelAccents";

interface StorageBlueprintHeroProps {
  tools: AgentToggleItem[];
  enabledIds: Set<string>;
  unclogged: boolean;
  xray: boolean;
  onToggleTool: (id: string) => void;
  onToggleUnclog: () => void;
}

export function StorageBlueprintHero({
  tools,
  enabledIds,
  unclogged,
  xray,
  onToggleTool,
  onToggleUnclog,
}: StorageBlueprintHeroProps) {
  const activeTools = tools.filter((t) => enabledIds.has(t.id));
  const reclaimableGb = activeTools.reduce((sum, t) => sum + t.gb, 0);
  const totalDriveGb = 476;
  const baseOsGb = 264;
  const usedBeforeGb = Math.min(totalDriveGb - 12, baseOsGb + reclaimableGb * 2.2);
  const usedAfterGb = Math.max(baseOsGb, usedBeforeGb - reclaimableGb);
  const displayUsedGb = unclogged ? usedAfterGb : usedBeforeGb;
  const usedPct = Math.round((displayUsedGb / totalDriveGb) * 100);
  const freeGb = Math.max(0, totalDriveGb - displayUsedGb);

  const leftTools = activeTools.filter((t) => t.calloutSide === "left");
  const rightTools = activeTools.filter((t) => t.calloutSide === "right");

  const borderCls = xray ? "border-white/15" : "border-[#D8DCE3]";
  const panelBg = xray ? "bg-[#0E1015]/90" : "bg-white/95";
  const mutedText = xray ? "text-zinc-400" : "text-[#5C6473]";
  const inkText = xray ? "text-zinc-100" : "text-[#111317]";

  return (
    <div
      className={`relative overflow-hidden rounded-xl border transition-colors duration-300 ${borderCls} ${panelBg} ${
        xray ? "blueprint-grid-xray" : "blueprint-grid-light"
      }`}
    >
      {/* Top Blueprint Telemetry Header */}
      <div
        className={`flex flex-wrap items-center justify-between gap-3 border-b px-4 py-2.5 font-mono text-[11px] ${borderCls}`}
      >
        <div className="flex flex-wrap items-center gap-3">
          <span className={inkText}>
            SPEC // C:\ VOLUME TELEMETRY
          </span>
          <span className="inline-flex items-center gap-1.5 text-emerald-600 dark:text-emerald-400">
            <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />
            LOCK CHECK: PASS
          </span>
          <span className={mutedText}>ZERO RECYCLE BIN OVERHEAD</span>
        </div>

        <button
          type="button"
          onClick={onToggleUnclog}
          className={`inline-flex items-center gap-1.5 rounded-md border px-3 py-1 font-mono text-[11px] font-semibold transition active:translate-y-px ${
            unclogged
              ? xray
                ? "border-white/20 bg-white/10 text-white hover:bg-white/15"
                : "border-[#111317] bg-white text-[#111317] hover:bg-zinc-100"
              : "border-emerald-600 bg-emerald-600 text-white hover:bg-emerald-500"
          }`}
        >
          {unclogged ? (
            <>
              <RotateCcw className="h-3 w-3" />
              Reset Clutter
            </>
          ) : (
            <>
              <Sparkles className="h-3 w-3" />
              Simulate Unclog (-{reclaimableGb.toFixed(1)} GB)
            </>
          )}
        </button>
      </div>

      {/* Tool Selector Pills */}
      <div className={`flex flex-wrap items-center gap-1.5 border-b px-4 py-2.5 ${borderCls}`}>
        <span className={`mr-1 font-mono text-[10px] uppercase tracking-wider ${mutedText}`}>
          Stack on your C: drive:
        </span>
        {tools.map((tool) => {
          const active = enabledIds.has(tool.id);
          return (
            <button
              key={tool.id}
              type="button"
              onClick={() => onToggleTool(tool.id)}
              aria-pressed={active}
              className={`inline-flex items-center gap-1 rounded border px-2 py-0.5 font-mono text-[11px] transition active:translate-y-px ${
                active
                  ? xray
                    ? "border-emerald-400/50 bg-emerald-500/15 text-emerald-200"
                    : "border-[#111317] bg-[#111317] text-white"
                  : xray
                    ? "border-white/10 bg-transparent text-zinc-400 hover:border-white/25"
                    : "border-[#D8DCE3] bg-white text-[#5C6473] hover:border-[#111317]"
              }`}
            >
              {active && <Check className="h-2.5 w-2.5" />}
              {tool.name}
            </button>
          );
        })}
      </div>

      {/* Architectural Callout Stage */}
      <div className="grid grid-cols-1 items-center gap-6 px-5 py-7 lg:grid-cols-12">
        {/* Left Callout Leader Stack */}
        <div className="space-y-3 lg:col-span-4">
          {leftTools.length === 0 ? (
            <div className={`rounded border border-dashed p-3 font-mono text-[11px] ${borderCls} ${mutedText}`}>
              Toggle Cursor, Claude Code, Codex, or pnpm above to inspect left-rail telemetry.
            </div>
          ) : (
            leftTools.map((tool) => (
              <div
                key={tool.id}
                className={`group relative rounded border p-2.5 transition-all duration-500 ${borderCls} ${
                  xray ? "bg-[#11141B]/90" : "bg-white"
                } ${unclogged ? "opacity-55" : "opacity-100"}`}
              >
                <div className="flex items-center justify-between gap-2 font-mono text-[11px]">
                  <span className={`font-semibold ${inkText}`}>{tool.shortLabel}</span>
                  <span
                    className={`tabular-nums font-semibold ${
                      unclogged
                        ? "text-emerald-600 line-through"
                        : tool.tier === "green"
                          ? "text-emerald-600"
                          : "text-amber-600"
                    }`}
                  >
                    {unclogged ? "0.0 GB" : `${tool.gb.toFixed(1)} GB`}
                  </span>
                </div>
                <div className={`mt-0.5 truncate font-mono text-[10px] ${mutedText}`}>
                  {tool.windowsPath}
                </div>
                <div className={`mt-1 text-[11px] ${mutedText}`}>{tool.method}</div>
                {/* Hairline horizontal leader to center core (desktop) */}
                <span
                  aria-hidden="true"
                  className={`pointer-events-none absolute -right-6 top-1/2 hidden h-px w-6 lg:block ${
                    xray ? "bg-white/25" : "bg-[#111317]/30"
                  }`}
                />
                <span
                  aria-hidden="true"
                  className={`pointer-events-none absolute -right-[27px] top-1/2 hidden h-1.5 w-1.5 -translate-y-1/2 border lg:block ${
                    unclogged
                      ? "border-emerald-500 bg-emerald-500"
                      : xray
                        ? "border-white/60 bg-[#090A0C]"
                        : "border-[#111317] bg-white"
                  }`}
                />
              </div>
            ))
          )}
        </div>

        {/* Floating Storage Core Centerpiece */}
        <div className="flex flex-col items-center justify-center lg:col-span-4">
          <div className="relative flex flex-col items-center">
            {/* Botanical pixel sprout blooms when unclogged */}
            <div
              className={`mb-1 transition-all duration-700 ${
                unclogged
                  ? "translate-y-0 scale-100 opacity-100"
                  : "pointer-events-none translate-y-3 scale-75 opacity-0"
              }`}
            >
              <PixelFlower className="h-12 w-10" />
            </div>

            {/* Layered Drive Core Visualization */}
            <div
              className={`relative w-64 rounded-lg border p-4 transition-all duration-500 ${borderCls} ${
                xray ? "bg-[#090A0C]" : "bg-[#FAFAFA]"
              } ${unclogged ? "-translate-y-1 shadow-lg" : "translate-y-0 shadow-sm"}`}
            >
              {/* Corner technical ticks */}
              <span className="absolute -left-1 -top-1 h-2 w-2 border-l-2 border-t-2 border-emerald-500" />
              <span className="absolute -right-1 -top-1 h-2 w-2 border-r-2 border-t-2 border-emerald-500" />
              <span className="absolute -bottom-1 -left-1 h-2 w-2 border-b-2 border-l-2 border-emerald-500" />
              <span className="absolute -bottom-1 -right-1 h-2 w-2 border-b-2 border-r-2 border-emerald-500" />

              <div className="flex items-center justify-between font-mono text-[10px] uppercase tracking-wider">
                <span className={mutedText}>LOCAL VOLUME C:\</span>
                <span
                  className={`font-semibold ${
                    unclogged ? "text-emerald-600" : usedPct >= 82 ? "text-red-600" : "text-amber-600"
                  }`}
                >
                  {unclogged ? "BREATHING" : `${usedPct}% LOADED`}
                </span>
              </div>

              {/* Dynamic stacked slabs showing physical decompression */}
              <div className="my-3.5 space-y-1.5">
                {activeTools.map((tool) => (
                  <div
                    key={tool.id}
                    className={`flex items-center justify-between overflow-hidden rounded-sm border px-2 font-mono text-[10px] transition-all duration-500 ${
                      unclogged
                        ? "h-0 border-transparent py-0 opacity-0"
                        : tool.tier === "green"
                          ? xray
                            ? "h-6 border-emerald-500/35 bg-emerald-500/15 text-emerald-200"
                            : "h-6 border-emerald-600/30 bg-emerald-50 text-emerald-900"
                          : xray
                            ? "h-6 border-amber-500/35 bg-amber-500/15 text-amber-200"
                            : "h-6 border-amber-600/30 bg-amber-50 text-amber-900"
                    }`}
                  >
                    <span className="truncate">{tool.shortLabel}</span>
                    <span className="tabular-nums">{tool.gb.toFixed(1)}G</span>
                  </div>
                ))}

                {/* Always-Protected OS + Credentials Core */}
                <div
                  className={`flex h-9 items-center justify-between rounded-sm border px-2.5 font-mono text-[10px] ${
                    xray
                      ? "border-white/15 bg-white/5 text-zinc-300"
                      : "border-[#D0D5DD] bg-white text-[#111317]"
                  }`}
                >
                  <span>WINDOWS + AUTH KEYS</span>
                  <span className="text-emerald-600">LOCKED SAFE</span>
                </div>
              </div>

              {/* Live C: Drive Bar */}
              <div className="h-2 w-full overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800">
                <div
                  className={`h-full rounded-full transition-all duration-700 ${
                    unclogged ? "bg-emerald-500" : usedPct >= 82 ? "bg-red-500" : "bg-amber-500"
                  }`}
                  style={{ width: `${usedPct}%` }}
                />
              </div>

              <div className="mt-2 flex items-baseline justify-between font-mono tabular-nums">
                <div>
                  <div className={`text-[10px] uppercase ${mutedText}`}>
                    {unclogged ? "RECLAIMED" : "DETECTED BLOAT"}
                  </div>
                  <div className="text-xl font-semibold text-emerald-600">
                    {reclaimableGb.toFixed(1)} GB
                  </div>
                </div>
                <div className="text-right">
                  <div className={`text-[10px] uppercase ${mutedText}`}>C: FREE SPACE</div>
                  <div className={`text-sm font-semibold ${inkText}`}>
                    {freeGb.toFixed(1)} GB
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>

        {/* Right Callout Leader Stack */}
        <div className="space-y-3 lg:col-span-4">
          {rightTools.length === 0 ? (
            <div className={`rounded border border-dashed p-3 font-mono text-[11px] ${borderCls} ${mutedText}`}>
              Toggle Ollama, WSL2, or Cargo above to inspect right-rail telemetry.
            </div>
          ) : (
            rightTools.map((tool) => (
              <div
                key={tool.id}
                className={`group relative rounded border p-2.5 transition-all duration-500 ${borderCls} ${
                  xray ? "bg-[#11141B]/90" : "bg-white"
                } ${unclogged ? "opacity-55" : "opacity-100"}`}
              >
                <span
                  aria-hidden="true"
                  className={`pointer-events-none absolute -left-6 top-1/2 hidden h-px w-6 lg:block ${
                    xray ? "bg-white/25" : "bg-[#111317]/30"
                  }`}
                />
                <span
                  aria-hidden="true"
                  className={`pointer-events-none absolute -left-[27px] top-1/2 hidden h-1.5 w-1.5 -translate-y-1/2 border lg:block ${
                    unclogged
                      ? "border-emerald-500 bg-emerald-500"
                      : xray
                        ? "border-white/60 bg-[#090A0C]"
                        : "border-[#111317] bg-white"
                  }`}
                />
                <div className="flex items-center justify-between gap-2 font-mono text-[11px]">
                  <span className={`font-semibold ${inkText}`}>{tool.shortLabel}</span>
                  <span
                    className={`tabular-nums font-semibold ${
                      unclogged
                        ? "text-emerald-600 line-through"
                        : tool.tier === "green"
                          ? "text-emerald-600"
                          : "text-amber-600"
                    }`}
                  >
                    {unclogged ? "0.0 GB" : `${tool.gb.toFixed(1)} GB`}
                  </span>
                </div>
                <div className={`mt-0.5 truncate font-mono text-[10px] ${mutedText}`}>
                  {tool.windowsPath}
                </div>
                <div className={`mt-1 text-[11px] ${mutedText}`}>{tool.method}</div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
