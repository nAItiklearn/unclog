import { useState } from "react";
import { Lock, ShieldAlert, ShieldCheck } from "lucide-react";
import { ANATOMY_ROWS, type Tier } from "../data/agents";

export function DriveAnatomySection({ xray }: { xray: boolean }) {
  const [filter, setFilter] = useState<"all" | Tier>("all");
  const rows = filter === "all" ? ANATOMY_ROWS : ANATOMY_ROWS.filter((r) => r.tier === filter);

  const borderCls = xray ? "border-white/15" : "border-[#D8DCE3]";
  const cardBg = xray ? "bg-[#0F1117]" : "bg-white";
  const mutedText = xray ? "text-zinc-400" : "text-[#5C6473]";
  const inkText = xray ? "text-zinc-100" : "text-[#111317]";

  return (
    <section
      id="anatomy"
      className={`border-t py-20 transition-colors duration-300 ${borderCls} ${
        xray ? "bg-[#090A0C]" : "bg-[#FAFAFA]"
      }`}
    >
      <div className="mx-auto max-w-6xl px-6">
        <div className="flex flex-wrap items-end justify-between gap-6">
          <div className="max-w-2xl">
            <div className={`font-mono text-[11px] uppercase tracking-widest ${mutedText}`}>
              01 // LIVE ANATOMY
            </div>
            <h2 className={`mt-2 font-serif text-4xl leading-tight tracking-tight sm:text-5xl ${inkText}`}>
              What is actually eating your C: drive.
            </h2>
            <p className={`mt-3 text-sm leading-relaxed sm:text-base ${mutedText}`}>
              AI coding agents scatter gigabytes across hidden AppData caches, uncompacted WSL2
              virtual disks, and months of JSONL transcripts. Unclog classifies every folder into
              three unambiguous safety tiers before touching a single byte.
            </p>
          </div>

          <div className={`inline-flex rounded-md border p-1 font-mono text-xs ${borderCls} ${cardBg}`}>
            {(
              [
                { id: "all", label: "All Paths" },
                { id: "green", label: "Green · Safe" },
                { id: "amber", label: "Amber · Review" },
                { id: "red", label: "Red · Protected" },
              ] as const
            ).map((btn) => (
              <button
                key={btn.id}
                type="button"
                onClick={() => setFilter(btn.id)}
                className={`rounded px-3 py-1.5 transition ${
                  filter === btn.id
                    ? xray
                      ? "bg-white text-[#090A0C] font-semibold"
                      : "bg-[#111317] text-white font-semibold"
                    : `${mutedText} hover:${inkText}`
                }`}
              >
                {btn.label}
              </button>
            ))}
          </div>
        </div>

        {/* Real Product UI Frame */}
        <div className={`mt-10 overflow-hidden rounded-xl border ${borderCls} ${cardBg}`}>
          <div
            className={`flex flex-wrap items-center justify-between gap-2 border-b px-5 py-3 font-mono text-[11px] ${borderCls} ${
              xray ? "bg-[#12151E]" : "bg-[#F4F5F7]"
            }`}
          >
            <div className="flex items-center gap-2">
              <span className="h-2.5 w-2.5 rounded-full bg-emerald-500" />
              <span className={inkText}>UNCLOG DESKTOP SCANNER · READ-ONLY INSPECTION</span>
            </div>
            <span className={mutedText}>RULES.JSON v2026.12.21 · DAY 0 RADAR ACTIVE</span>
          </div>

          <div className={`divide-y ${xray ? "divide-white/10" : "divide-[#E6E9EF]"}`}>
            {rows.map((row) => (
              <div
                key={row.id}
                className={`grid grid-cols-1 gap-3 px-5 py-4 transition sm:grid-cols-12 sm:items-center ${
                  xray ? "hover:bg-white/[0.02]" : "hover:bg-[#FAFAFA]"
                }`}
              >
                <div className="sm:col-span-5">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className={`text-sm font-semibold ${inkText}`}>{row.tool}</span>
                    {row.tier === "green" && (
                      <span className="inline-flex items-center gap-1 rounded border border-emerald-600/30 bg-emerald-500/10 px-2 py-0.5 font-mono text-[10px] font-semibold text-emerald-700 dark:text-emerald-300">
                        <ShieldCheck className="h-3 w-3" />
                        {row.tierLabel}
                      </span>
                    )}
                    {row.tier === "amber" && (
                      <span className="inline-flex items-center gap-1 rounded border border-amber-600/30 bg-amber-500/10 px-2 py-0.5 font-mono text-[10px] font-semibold text-amber-700 dark:text-amber-300">
                        <ShieldAlert className="h-3 w-3" />
                        {row.tierLabel}
                      </span>
                    )}
                    {row.tier === "red" && (
                      <span className="inline-flex items-center gap-1 rounded border border-red-600/30 bg-red-500/10 px-2 py-0.5 font-mono text-[10px] font-semibold text-red-700 dark:text-red-300">
                        <Lock className="h-3 w-3" />
                        {row.tierLabel}
                      </span>
                    )}
                  </div>
                  <div className={`mt-1 truncate font-mono text-[11px] ${mutedText}`}>
                    {row.path}
                  </div>
                </div>

                <div className={`text-xs leading-relaxed sm:col-span-5 ${mutedText}`}>
                  {row.detail}
                </div>

                <div className="flex items-baseline justify-between sm:col-span-2 sm:flex-col sm:items-end">
                  <span className={`font-mono text-sm font-semibold tabular-nums ${inkText}`}>
                    {row.footprint}
                  </span>
                  <span className={`font-mono text-[10px] ${mutedText}`}>{row.action}</span>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}
