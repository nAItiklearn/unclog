import { PixelFlower } from "./PixelAccents";

/**
 * Delicate living botanical meadow footer inspired by reference `image.png`:
 * crisp white canvas grounded by warm illustrated wildflowers representing a light,
 * calm, breathing machine after reclaiming 40+ GB of invisible agent clutter.
 */
export function BotanicalFooter() {
  return (
    <footer className="relative overflow-hidden border-t border-[#E4E6EC] bg-white pt-16 text-[#111317]">
      <div className="mx-auto max-w-6xl px-6">
        <div className="grid grid-cols-1 items-end gap-8 md:grid-cols-12">
          <div className="md:col-span-7">
            <div className="flex items-center gap-2.5">
              <PixelFlower className="h-8 w-6" />
              <span className="font-mono text-xs uppercase tracking-widest text-[#5C6473]">
                AFTER UNCLOG // LIGHTER MACHINE
              </span>
            </div>
            <h2 className="mt-3 font-serif text-3xl leading-tight text-[#111317] sm:text-4xl">
              Give your C: drive room to breathe again.
            </h2>
            <p className="mt-2 max-w-xl text-sm leading-relaxed text-[#5C6473]">
              Built in Rust + Tauri v2 by Naitik for Windows developers tired of guessing which
              hidden AI agent folder is safe to clear.
            </p>
          </div>

          <div className="flex flex-col items-start gap-2 font-mono text-xs text-[#5C6473] md:col-span-5 md:items-end">
            <a
              href="https://github.com/nAItiklearn/unclog"
              target="_blank"
              rel="noreferrer"
              className="text-[#111317] underline decoration-[#D8DCE3] underline-offset-4 transition hover:decoration-[#111317]"
            >
              github.com/nAItiklearn/unclog
            </a>
            <a
              href="https://github.com/nAItiklearn/unclog/blob/main/rules/rules.json"
              target="_blank"
              rel="noreferrer"
              className="transition hover:text-[#111317]"
            >
              Open-source rules.json manifest
            </a>
            <span className="text-[11px] text-[#8B93A3]">
              Unclog v0.1 Free Beta · Native Windows · Zero telemetry
            </span>
          </div>
        </div>
      </div>

      {/* Delicate Illustrated Wildflower Meadow Accent Strip */}
      <div className="mx-auto mt-10 max-w-6xl px-4" aria-hidden="true">
        <svg
          viewBox="0 0 1120 130"
          fill="none"
          className="h-28 w-full sm:h-32"
          preserveAspectRatio="xMidYMax meet"
        >
          {/* Soft ground shadow */}
          <ellipse cx="560" cy="122" rx="480" ry="7" fill="#E8ECE4" opacity="0.7" />

          {/* Stems & sage meadow blades */}
          <g stroke="#5F7E52" strokeLinecap="round" strokeWidth="1.6">
            <path d="M130 120 Q125 90 118 68" className="meadow-sway" />
            <path d="M158 120 Q162 84 170 58" className="meadow-sway-alt" />
            <path d="M210 120 Q206 88 198 62" className="meadow-sway" />
            <path d="M258 120 Q262 78 272 44" className="meadow-sway-alt" />
            <path d="M312 120 Q306 76 296 42" className="meadow-sway" />
            <path d="M368 120 Q374 72 385 34" className="meadow-sway-alt" />
            <path d="M432 120 Q426 80 420 50" className="meadow-sway" />
            <path d="M495 120 Q502 68 514 28" className="meadow-sway-alt" />
            <path d="M562 120 Q556 76 548 42" className="meadow-sway" />
            <path d="M628 120 Q636 70 648 30" className="meadow-sway-alt" />
            <path d="M694 120 Q688 80 680 48" className="meadow-sway" />
            <path d="M754 120 Q762 74 774 38" className="meadow-sway-alt" />
            <path d="M818 120 Q812 86 804 56" className="meadow-sway" />
            <path d="M880 120 Q888 82 898 52" className="meadow-sway-alt" />
            <path d="M944 120 Q938 92 930 68" className="meadow-sway" />
            <path d="M994 120 Q1000 94 1008 72" className="meadow-sway-alt" />
          </g>

          {/* Soft grass tufts */}
          <g stroke="#8AA97B" strokeLinecap="round" strokeWidth="1.2" opacity="0.85">
            <path d="M100 120 Q106 102 114 96" />
            <path d="M185 120 Q180 100 174 92" />
            <path d="M340 120 Q346 98 354 88" />
            <path d="M464 120 Q458 98 450 90" />
            <path d="M594 120 Q602 98 612 86" />
            <path d="M726 120 Q720 102 712 92" />
            <path d="M850 120 Q858 102 868 92" />
            <path d="M972 120 Q966 104 960 96" />
          </g>

          {/* Warm marigolds & poppies */}
          <g className="meadow-sway">
            <circle cx="118" cy="66" r="6" fill="#F97316" />
            <circle cx="118" cy="66" r="2.2" fill="#FDE047" />
            <circle cx="296" cy="40" r="7" fill="#FB923C" />
            <circle cx="296" cy="40" r="2.6" fill="#FEF08A" />
            <circle cx="548" cy="40" r="7.5" fill="#FACC15" />
            <circle cx="548" cy="40" r="2.8" fill="#B45309" />
            <circle cx="804" cy="54" r="6.5" fill="#F472B6" />
            <circle cx="804" cy="54" r="2.2" fill="#FEF08A" />
            <circle cx="930" cy="66" r="5.5" fill="#F59E0B" />
            <circle cx="930" cy="66" r="2" fill="#FEF3C7" />
          </g>

          {/* Cornflowers, daisies & airy white seed-heads */}
          <g className="meadow-sway-alt">
            <circle cx="170" cy="56" r="5.5" fill="#FDE047" />
            <circle cx="272" cy="42" r="6" fill="#F1F5F9" stroke="#CBD5E1" strokeWidth="1" />
            <circle cx="272" cy="42" r="2" fill="#94A3B8" />
            <circle cx="385" cy="32" r="6.5" fill="#F8FAFC" stroke="#CBD5E1" strokeWidth="1" />
            <circle cx="385" cy="32" r="2.2" fill="#EAB308" />
            <circle cx="514" cy="26" r="6" fill="#60A5FA" />
            <circle cx="514" cy="26" r="2.2" fill="#EFF6FF" />
            <circle cx="648" cy="28" r="7" fill="#FBBF24" />
            <circle cx="648" cy="28" r="2.5" fill="#78350F" />
            <circle cx="774" cy="36" r="6.5" fill="#FB7185" />
            <circle cx="774" cy="36" r="2.4" fill="#FEF08A" />
            <circle cx="898" cy="50" r="6" fill="#60A5FA" />
            <circle cx="898" cy="50" r="2" fill="#DBEAFE" />
            <circle cx="1008" cy="70" r="5" fill="#FACC15" />
          </g>

          {/* Lower wildflower scatter */}
          <g opacity="0.92">
            <circle cx="198" cy="60" r="5" fill="#FDA4AF" />
            <circle cx="236" cy="92" r="4.5" fill="#F97316" />
            <circle cx="348" cy="84" r="5" fill="#FACC15" />
            <circle cx="420" cy="48" r="5.5" fill="#FDE047" />
            <circle cx="470" cy="86" r="4.8" fill="#F472B6" />
            <circle cx="590" cy="78" r="5" fill="#FB923C" />
            <circle cx="680" cy="46" r="5.5" fill="#93C5FD" />
            <circle cx="728" cy="88" r="4.6" fill="#FACC15" />
            <circle cx="852" cy="84" r="4.5" fill="#FDA4AF" />
          </g>

          {/* Tiny yellow songbird perched on the central stem */}
          <g transform="translate(502, 16)">
            <ellipse cx="10" cy="8" rx="7" ry="4.5" fill="#FACC15" />
            <circle cx="15" cy="5" r="3" fill="#1E293B" />
            <path d="M18 5 L21 6 L18 7 Z" fill="#F59E0B" />
            <path d="M3 8 L-2 11 L4 10 Z" fill="#1E293B" />
          </g>
        </svg>
      </div>
    </footer>
  );
}
