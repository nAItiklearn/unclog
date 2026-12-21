export function SafetyProofSection({ xray }: { xray: boolean }) {
  const borderCls = xray ? "border-white/15" : "border-[#D8DCE3]";
  const cardBg = xray ? "bg-[#0F1117]" : "bg-white";
  const mutedText = xray ? "text-zinc-400" : "text-[#5C6473]";
  const inkText = xray ? "text-zinc-100" : "text-[#111317]";

  const cards = [
    {
      index: "01",
      tag: "ZERO RECYCLE BIN PARADOX",
      title: "Direct Delete + 14-Day zstd Quarantine",
      body: "Sending 32 GB to the Windows Recycle Bin frees zero bytes on C: and silently hard-deletes deep paths over 260 characters. Unclog deletes regenerable Green caches directly via \\\\?\\ extended paths and packs Amber transcripts into zstd archives (~85% instant reduction) with 1-click Undo for 14 days.",
      diagram: (
        <svg viewBox="0 0 260 64" className="h-16 w-full" aria-hidden="true">
          <rect x="4" y="10" width="68" height="20" rx="2" fill="none" stroke="currentColor" strokeOpacity="0.35" />
          <text x="38" y="23" textAnchor="middle" fontSize="8" fontFamily="JetBrains Mono" fill="currentColor">GREEN CACHE</text>
          <path d="M72 20 L170 20" stroke="#10B981" strokeWidth="1.5" className="blueprint-pulse" />
          <rect x="172" y="10" width="84" height="20" rx="2" fill="none" stroke="#10B981" />
          <text x="214" y="23" textAnchor="middle" fontSize="8" fontFamily="JetBrains Mono" fill="#10B981">C: FREED NOW</text>

          <rect x="4" y="38" width="68" height="20" rx="2" fill="none" stroke="currentColor" strokeOpacity="0.35" />
          <text x="38" y="51" textAnchor="middle" fontSize="8" fontFamily="JetBrains Mono" fill="currentColor">AMBER LOGS</text>
          <path d="M72 48 L120 48" stroke="#D97706" strokeWidth="1.5" className="blueprint-pulse" />
          <rect x="122" y="38" width="46" height="20" rx="2" fill="none" stroke="#D97706" />
          <text x="145" y="51" textAnchor="middle" fontSize="8" fontFamily="JetBrains Mono" fill="#D97706">ZSTD</text>
          <path d="M168 48 L194 48" stroke="#D97706" strokeWidth="1.5" />
          <rect x="196" y="38" width="60" height="20" rx="2" fill="none" stroke="currentColor" strokeOpacity="0.35" />
          <text x="226" y="51" textAnchor="middle" fontSize="8" fontFamily="JetBrains Mono" fill="currentColor">14D UNDO</text>
        </svg>
      ),
    },
    {
      index: "02",
      tag: "ZERO BROKEN UPDATERS",
      title: "Tier 1 Native Env Vars First",
      body: "Never symlink whole app roots like %APPDATA%\\Cursor where Electron updaters break on cross-volume renames. Unclog moves Ollama, Cargo, HuggingFace, Claude Code, and WSL2 natively using official environment variables and `wsl --manage --move` — and adapts to Cold Compression on single-drive laptops.",
      diagram: (
        <svg viewBox="0 0 260 64" className="h-16 w-full" aria-hidden="true">
          <rect x="4" y="22" width="64" height="20" rx="2" fill="none" stroke="currentColor" strokeOpacity="0.35" />
          <text x="36" y="35" textAnchor="middle" fontSize="8" fontFamily="JetBrains Mono" fill="currentColor">C:\ SRC</text>
          <path d="M68 32 L106 16 M68 32 L106 32 M68 32 L106 48" stroke="#059669" strokeWidth="1.3" className="blueprint-pulse" />
          <rect x="108" y="6" width="146" height="16" rx="2" fill="none" stroke="currentColor" strokeOpacity="0.3" />
          <text x="181" y="17" textAnchor="middle" fontSize="7.5" fontFamily="JetBrains Mono" fill="currentColor">OLLAMA_MODELS / CARGO_HOME</text>
          <rect x="108" y="25" width="146" height="16" rx="2" fill="none" stroke="#10B981" />
          <text x="181" y="36" textAnchor="middle" fontSize="7.5" fontFamily="JetBrains Mono" fill="#10B981">WSL --MANAGE --MOVE D:</text>
          <rect x="108" y="44" width="146" height="16" rx="2" fill="none" stroke="currentColor" strokeOpacity="0.3" />
          <text x="181" y="55" textAnchor="middle" fontSize="7.5" fontFamily="JetBrains Mono" fill="currentColor">BYTE-VERIFIED + ROLLBACK</text>
        </svg>
      ),
    },
    {
      index: "03",
      tag: "WINDOWS FILESYSTEM GUARDS",
      title: "OneDrive, BitLocker & Lock Safety",
      body: "Skips OneDrive cloud placeholders so scanning never triggers downloads onto C:. Matches `node.exe` strictly by command line so your Vite dev server is never killed. Runs an instant non-destructive rename probe + Windows Restart Manager lookup and warns if C: is BitLocker-encrypted while D: is not.",
      diagram: (
        <svg viewBox="0 0 260 64" className="h-16 w-full" aria-hidden="true">
          <rect x="4" y="12" width="76" height="40" rx="2" fill="none" stroke="currentColor" strokeOpacity="0.35" />
          <text x="42" y="29" textAnchor="middle" fontSize="7.5" fontFamily="JetBrains Mono" fill="currentColor">PREFLIGHT</text>
          <text x="42" y="41" textAnchor="middle" fontSize="7.5" fontFamily="JetBrains Mono" fill="#10B981">4 GUARDS</text>
          <path d="M80 32 L116 32" stroke="#10B981" strokeWidth="1.5" className="blueprint-pulse" />
          <rect x="118" y="8" width="138" height="48" rx="2" fill="none" stroke="currentColor" strokeOpacity="0.35" />
          <text x="128" y="22" fontSize="7.5" fontFamily="JetBrains Mono" fill="currentColor">✓ RECALL_ON_DATA_ACCESS SKIP</text>
          <text x="128" y="35" fontSize="7.5" fontFamily="JetBrains Mono" fill="currentColor">✓ CMDLINE PROCESS MATCH</text>
          <text x="128" y="48" fontSize="7.5" fontFamily="JetBrains Mono" fill="#10B981">✓ BITLOCKER + RSTRTMGR</text>
        </svg>
      ),
    },
  ];

  return (
    <section
      id="safety"
      className={`border-t py-20 transition-colors duration-300 ${borderCls} ${
        xray ? "bg-[#0C0E13]" : "bg-white"
      }`}
    >
      <div className="mx-auto max-w-6xl px-6">
        <div className="max-w-2xl">
          <div className={`font-mono text-[11px] uppercase tracking-widest ${mutedText}`}>
            02 // SAFETY ARCHITECTURE
          </div>
          <h2 className={`mt-2 font-serif text-4xl leading-tight tracking-tight sm:text-5xl ${inkText}`}>
            Built not to break your setup.
          </h2>
          <p className={`mt-3 text-sm leading-relaxed sm:text-base ${mutedText}`}>
            Storage tools live or die by trust. Every destructive or relocation step runs a
            canonicalized path check, lock probe, and dry-run preview in Rust before executing.
          </p>
        </div>

        <div className="mt-10 grid grid-cols-1 gap-5 lg:grid-cols-3">
          {cards.map((card) => (
            <article
              key={card.index}
              className={`flex flex-col justify-between rounded-xl border p-6 transition hover:-translate-y-0.5 ${borderCls} ${cardBg}`}
            >
              <div>
                <div className="flex items-center justify-between font-mono text-[10px] uppercase tracking-wider">
                  <span className={mutedText}>{card.tag}</span>
                  <span className="text-emerald-600">{card.index}</span>
                </div>
                <h3 className={`mt-3 font-serif text-2xl leading-snug ${inkText}`}>
                  {card.title}
                </h3>
                <p className={`mt-2.5 text-xs leading-relaxed sm:text-sm ${mutedText}`}>
                  {card.body}
                </p>
              </div>

              <div className={`mt-6 border-t pt-4 ${borderCls} ${inkText}`}>
                {card.diagram}
              </div>
            </article>
          ))}
        </div>
      </div>
    </section>
  );
}
