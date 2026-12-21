import { Check, Download, ExternalLink } from "lucide-react";

export function PricingSection({ xray }: { xray: boolean }) {
  const borderCls = xray ? "border-white/15" : "border-[#D8DCE3]";
  const cardBg = xray ? "bg-[#0F1117]" : "bg-white";
  const mutedText = xray ? "text-zinc-400" : "text-[#5C6473]";
  const inkText = xray ? "text-zinc-100" : "text-[#111317]";

  return (
    <section
      id="pricing"
      className={`border-t py-20 transition-colors duration-300 ${borderCls} ${
        xray ? "bg-[#090A0C]" : "bg-[#FAFAFA]"
      }`}
    >
      <div className="mx-auto max-w-6xl px-6">
        <div className="max-w-2xl">
          <div className={`font-mono text-[11px] uppercase tracking-widest ${mutedText}`}>
            03 // PRICING &amp; TRUST
          </div>
          <h2 className={`mt-2 font-serif text-4xl leading-tight tracking-tight sm:text-5xl ${inkText}`}>
            Free beta now. One-time license at v1.0.
          </h2>
          <p className={`mt-3 text-sm leading-relaxed sm:text-base ${mutedText}`}>
            Zero subscriptions, zero background daemons, zero telemetry. Inspect every rule in our
            public GitHub repository before installing.
          </p>
        </div>

        <div className="mt-10 grid grid-cols-1 gap-6 md:grid-cols-2">
          {/* v0.1 Free Beta */}
          <div className={`flex flex-col justify-between rounded-xl border p-7 ${borderCls} ${cardBg}`}>
            <div>
              <div className="flex items-center justify-between font-mono text-xs">
                <span className="rounded border border-emerald-600/30 bg-emerald-500/10 px-2 py-0.5 font-semibold text-emerald-700 dark:text-emerald-300">
                  AVAILABLE NOW
                </span>
                <span className={mutedText}>WINDOWS 10 / 11 (x64)</span>
              </div>
              <h3 className={`mt-4 font-serif text-3xl ${inkText}`}>v0.1 Free Beta</h3>
              <div className={`mt-2 flex items-baseline gap-2 font-mono ${inkText}`}>
                <span className="text-3xl font-semibold">$0</span>
                <span className={`text-xs ${mutedText}`}>/ ₹0 · zero account required</span>
              </div>

              <ul className={`mt-6 space-y-2.5 text-sm ${mutedText}`}>
                {[
                  "Read-only parallel scanner for 16+ AI coding agents & dev caches",
                  "Day 0 Unknown Bloat Radar (>250 MB unlisted AppData folders)",
                  "Mode A Direct Delete for Safe Green caches + 14d zstd Quarantine",
                  "WSL2 ext4.vhdx Compactor + native `wsl --manage --move`",
                  "Tier 1 Native Env Var Relocator (Ollama, Cargo, HuggingFace, Claude)",
                ].map((line) => (
                  <li key={line} className="flex items-start gap-2.5">
                    <Check className="mt-0.5 h-4 w-4 shrink-0 text-emerald-600" />
                    <span>{line}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="mt-8 flex flex-wrap gap-3">
              <a
                href="https://github.com/nAItiklearn/unclog/releases/latest"
                target="_blank"
                rel="noreferrer"
                className={`inline-flex flex-1 items-center justify-center gap-2 rounded-md px-4 py-2.5 text-sm font-semibold transition active:translate-y-px ${
                  xray
                    ? "bg-emerald-500 text-[#09110D] hover:bg-emerald-400"
                    : "bg-[#111317] text-white hover:bg-[#232732]"
                }`}
              >
                <Download className="h-4 w-4" />
                Download v0.1 Free Beta
              </a>
            </div>
          </div>

          {/* v1.0 Pro One-Time */}
          <div className={`flex flex-col justify-between rounded-xl border p-7 ${borderCls} ${cardBg}`}>
            <div>
              <div className="flex items-center justify-between font-mono text-xs">
                <span className={mutedText}>COMING AFTER BETA</span>
                <span className={mutedText}>DODO PAYMENTS · USD &amp; INR</span>
              </div>
              <h3 className={`mt-4 font-serif text-3xl ${inkText}`}>v1.0 Pro</h3>
              <div className={`mt-2 flex flex-wrap items-baseline gap-2 font-mono ${inkText}`}>
                <span className="text-3xl font-semibold">$19</span>
                <span className={`text-xs ${mutedText}`}>
                  / ₹999 India · one-time (Founding 48h: $14 / ₹799)
                </span>
              </div>

              <ul className={`mt-6 space-y-2.5 text-sm ${mutedText}`}>
                {[
                  "Everything in v0.1 Free Beta forever, on 1 PC ($29 / ₹1,499 for 2 PCs)",
                  "Tier 2 Crash-Safe Subfolder NTFS Junctions (7-step state machine)",
                  "Startup Junction Health Check + 1-click updater repair",
                  "Ed25519 signed remote `rules.json` silent updates",
                  "Azure Trusted Signing binary for clean Windows SmartScreen trust",
                ].map((line) => (
                  <li key={line} className="flex items-start gap-2.5">
                    <Check className="mt-0.5 h-4 w-4 shrink-0 text-emerald-600" />
                    <span>{line}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="mt-8">
              <a
                href="https://github.com/nAItiklearn/unclog/blob/main/rules/rules.json"
                target="_blank"
                rel="noreferrer"
                className={`inline-flex w-full items-center justify-center gap-2 rounded-md border px-4 py-2.5 text-sm font-medium transition active:translate-y-px ${borderCls} ${inkText} ${
                  xray ? "hover:bg-white/5" : "hover:bg-zinc-50"
                }`}
              >
                Inspect Open `rules.json` on GitHub
                <ExternalLink className="h-3.5 w-3.5" />
              </a>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
