/** Crafted pixel-art accents inspired by editorial indie software (shape-rendering="crispEdges") */

export function PixelFlower({ className = "h-12 w-10" }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 16 20"
      fill="none"
      shapeRendering="crispEdges"
      aria-hidden="true"
      className={className}
    >
      {/* Petals (warm marigold yellow + soft amber center) */}
      <rect x="6" y="1" width="4" height="1" fill="#FDE047" />
      <rect x="4" y="2" width="8" height="1" fill="#FACC15" />
      <rect x="3" y="3" width="10" height="2" fill="#FDE047" />
      <rect x="5" y="3" width="6" height="2" fill="#F59E0B" />
      <rect x="6" y="4" width="4" height="1" fill="#D97706" />
      <rect x="2" y="5" width="12" height="2" fill="#FACC15" />
      <rect x="4" y="5" width="8" height="2" fill="#FBBF24" />
      <rect x="3" y="7" width="10" height="1" fill="#F59E0B" />
      <rect x="5" y="8" width="6" height="1" fill="#D97706" />
      {/* Calyx & stem */}
      <rect x="6" y="9" width="4" height="1" fill="#4D7C0F" />
      <rect x="7" y="10" width="2" height="9" fill="#3F6212" />
      {/* Left leaf */}
      <rect x="3" y="13" width="4" height="1" fill="#84CC16" />
      <rect x="2" y="14" width="5" height="2" fill="#65A30D" />
      <rect x="4" y="16" width="3" height="1" fill="#4D7C0F" />
      {/* Right leaf */}
      <rect x="9" y="12" width="4" height="1" fill="#84CC16" />
      <rect x="9" y="13" width="5" height="2" fill="#65A30D" />
      <rect x="9" y="15" width="3" height="1" fill="#4D7C0F" />
      {/* Ground root pixels */}
      <rect x="5" y="19" width="6" height="1" fill="#A3B18A" />
    </svg>
  );
}

export function PixelDriveMark({ xray = false }: { xray?: boolean }) {
  const frame = xray ? "#34D399" : "#111317";
  const accent = "#10B981";
  return (
    <svg
      viewBox="0 0 12 12"
      fill="none"
      shapeRendering="crispEdges"
      aria-hidden="true"
      className="h-4 w-4"
    >
      <rect x="1" y="1" width="10" height="1" fill={frame} />
      <rect x="1" y="10" width="10" height="1" fill={frame} />
      <rect x="1" y="2" width="1" height="8" fill={frame} />
      <rect x="10" y="2" width="1" height="8" fill={frame} />
      <rect x="3" y="4" width="6" height="1" fill={accent} />
      <rect x="3" y="6" width="4" height="1" fill={frame} />
      <rect x="8" y="8" width="1" height="1" fill={accent} />
    </svg>
  );
}
