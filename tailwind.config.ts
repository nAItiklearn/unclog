import type { Config } from "tailwindcss";

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        canvas: "var(--bg)",
        panel: "var(--bg-elevated)",
        muted: "var(--bg-muted)",
        hover: "var(--bg-hover)",
        line: "var(--border)",
        ink: "var(--text)",
        mute: "var(--text-muted)",
        faint: "var(--text-faint)",
        safe: "var(--safe)",
        review: "var(--review)",
        protect: "var(--protect)",
        "safe-soft": "var(--safe-soft)",
        "review-soft": "var(--review-soft)",
        "protect-soft": "var(--protect-soft)",
        accent: "var(--accent)",
        "accent-ink": "var(--accent-ink)",
      },
      fontFamily: {
        sans: ['"Segoe UI"', '"IBM Plex Sans"', "Candara", "sans-serif"],
        mono: ['"Cascadia Mono"', '"IBM Plex Mono"', "Consolas", "ui-monospace", "monospace"],
      },
    },
  },
  plugins: [],
} satisfies Config;
