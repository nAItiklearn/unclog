import type { SafetyTier } from "../types";

const TIER_COPY: Record<SafetyTier, { label: string; className: string }> = {
  green: { label: "Safe", className: "bg-safe-soft text-safe" },
  amber: { label: "Review", className: "bg-review-soft text-review" },
  red: { label: "Protected", className: "bg-protect-soft text-protect" },
};

export function TierBadge({ tier }: { tier: SafetyTier }) {
  const copy = TIER_COPY[tier];
  return (
    <span className={`rounded px-1.5 py-0.5 text-[11px] font-medium ${copy.className}`}>
      {copy.label}
    </span>
  );
}
