import { useState } from "react";
import { Download, ExternalLink, Eye, Layers } from "lucide-react";
import { HERO_TOOLS } from "./data/agents";
import { PixelDriveMark } from "./components/PixelAccents";
import { StorageBlueprintHero } from "./components/StorageBlueprintHero";
import { DriveAnatomySection } from "./components/DriveAnatomySection";
import { SafetyProofSection } from "./components/SafetyProofSection";
import { PricingSection } from "./components/PricingSection";
import { BotanicalFooter } from "./components/BotanicalFooter";

export default function App() {
  const [xray, setXray] = useState(false);
  const [unclogged, setUnclogged] = useState(false);
  const [enabledIds, setEnabledIds] = useState<Set<string>>(
    () => new Set(HERO_TOOLS.filter((t) => t.defaultEnabled).map((t) => t.id))
  );

  function toggleTool(id: string) {
    setEnabledIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        if (next.size > 1) next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  }

  const borderCls = xray ? "border-white/15" : "border-[#E4E6EC]";
  const mutedText = xray ? "text-zinc-400" : "text-[#5C6473]";
  const inkText = xray ? "text-zinc-100" : "text-[#111317]";

  return (
    <div
      className={`min-h-screen transition-colors duration-300 ${
        xray ? "bg-[#090A0C] text-zinc-100" : "bg-[#FAFAFA] text-[#111317]"
      }`}
    >
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded focus:bg-[#111317] focus:px-3 focus:py-2 focus:text-xs focus:text-white"
      >
        Skip to content
      </a>

      {/* Navigation */}
      <header
        className={`sticky top-0 z-40 border-b backdrop-blur-md transition-colors duration-300 ${borderCls} ${
          xray ? "bg-[#090A0C]/90" : "bg-[#FAFAFA]/90"
        }`}
      >
        <div className="mx-auto flex h-14 max-w-6xl items-center justify-between px-6">
          <a href="#" className="flex items-center gap-2 font-mono text-sm font-semibold tracking-tight">
            <PixelDriveMark xray={xray} />
            <span>UNCLOG</span>
            <span className={`hidden text-[11px] font-normal sm:inline ${mutedText}`}>
              v0.1 BETA
            </span>
          </a>

          {/* Center Blueprint / X-Ray Reality Toggle */}
          <button
            type="button"
            onClick={() => setXray((v) => !v)}
            aria-pressed={xray}
            className={`inline-flex items-center gap-1.5 rounded-full border px-3 py-1 font-mono text-[11px] transition active:translate-y-px ${borderCls} ${
              xray
                ? "bg-white/10 text-emerald-300 hover:bg-white/15"
                : "bg-white text-[#111317] hover:bg-zinc-100"
            }`}
          >
            {xray ? <Layers className="h-3 w-3" /> : <Eye className="h-3 w-3" />}
            {xray ? "BLUEPRINT VIEW" : "X-RAY VIEW"}
          </button>

          <nav className="flex items-center gap-5 text-xs font-medium">
            <a href="#anatomy" className={`hidden transition hover:opacity-100 sm:inline ${mutedText}`}>
              Anatomy
            </a>
            <a href="#safety" className={`hidden transition hover:opacity-100 sm:inline ${mutedText}`}>
              Safety
            </a>
            <a href="#pricing" className={`hidden transition hover:opacity-100 sm:inline ${mutedText}`}>
              Pricing
            </a>
            <a
              href="https://github.com/nAItiklearn/unclog/releases/latest"
              target="_blank"
              rel="noreferrer"
              className={`rounded-md px-3 py-1.5 font-semibold transition active:translate-y-px ${
                xray
                  ? "bg-emerald-500 text-[#09110D] hover:bg-emerald-400"
                  : "bg-[#111317] text-white hover:bg-[#242834]"
              }`}
            >
              Download
            </a>
          </nav>
        </div>
      </header>

      <main id="main-content">
        {/* Hero Section */}
        <section className="animate-hero-enter mx-auto max-w-6xl px-6 pb-16 pt-10 sm:pt-14">
          {/* Telemetry Ribbon */}
          <div className={`flex flex-wrap items-center justify-between gap-2 font-mono text-[11px] uppercase tracking-wider ${mutedText}`}>
            <span>WINDOWS 11 · RUST + TAURI · 4.2 MB INSTALLER</span>
            <span>NATIVE STORAGE MANAGER FOR AI CODING AGENTS</span>
          </div>

          <div className="mt-6 grid grid-cols-1 items-end gap-6 lg:grid-cols-12">
            <div className="lg:col-span-8">
              <h1 className={`font-serif text-5xl leading-[1.03] tracking-tight sm:text-6xl lg:text-[68px] ${inkText}`}>
                Unclog your C: drive in ten seconds.
              </h1>
              <p className={`mt-4 max-w-2xl text-base leading-relaxed sm:text-lg ${mutedText}`}>
                Built for Windows developers running Cursor, Claude Code, Codex, Ollama, and WSL2.
                Inspect 20 to 60 GB of hidden agent caches, compact bloated{" "}
                <code className="font-mono text-[0.9em]">ext4.vhdx</code> disks, and move heavy
                stores off <code className="font-mono text-[0.9em]">C:</code> without breaking auth
                keys or auto-updaters.
              </p>
            </div>

            <div className="flex flex-wrap gap-3 lg:col-span-4 lg:justify-end">
              <a
                href="https://github.com/nAItiklearn/unclog/releases/latest"
                target="_blank"
                rel="noreferrer"
                className={`inline-flex items-center gap-2 rounded-md px-5 py-3 text-sm font-semibold transition active:translate-y-px ${
                  xray
                    ? "bg-emerald-500 text-[#09110D] hover:bg-emerald-400"
                    : "bg-[#111317] text-white hover:bg-[#232733]"
                }`}
              >
                <Download className="h-4 w-4" />
                Download v0.1 Free Beta
              </a>
              <a
                href="https://github.com/nAItiklearn/unclog/blob/main/rules/rules.json"
                target="_blank"
                rel="noreferrer"
                className={`inline-flex items-center gap-1.5 rounded-md border px-4 py-3 text-sm font-medium transition active:translate-y-px ${borderCls} ${inkText} ${
                  xray ? "hover:bg-white/5" : "hover:bg-white"
                }`}
              >
                Inspect rules.json
                <ExternalLink className="h-3.5 w-3.5" />
              </a>
            </div>
          </div>

          {/* Interactive Blueprint Centerpiece */}
          <div className="mt-8">
            <StorageBlueprintHero
              tools={HERO_TOOLS}
              enabledIds={enabledIds}
              unclogged={unclogged}
              xray={xray}
              onToggleTool={toggleTool}
              onToggleUnclog={() => setUnclogged((v) => !v)}
            />
          </div>
        </section>

        <DriveAnatomySection xray={xray} />
        <SafetyProofSection xray={xray} />
        <PricingSection xray={xray} />
      </main>

      <BotanicalFooter />
    </div>
  );
}
