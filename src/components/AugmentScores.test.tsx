import { renderToStaticMarkup } from "react-dom/server";
import { expect, it, vi } from "vitest";
import { AUGMENT_CATALOG } from "../data/augmentCatalog";
import { MOCK_SCENARIOS } from "../data/mockScenarios";
import { analyzeEnemyThreats } from "../engine/threats";
import { AugmentAdvisor } from "./AugmentAdvisor";
import { CardBadges } from "./CardBadges";
import { OverlayView } from "./OverlayView";

it("renders the numeric score in all three views and preserves long details", () => {
  const snapshot = MOCK_SCENARIOS[0].snapshot;
  const augment = AUGMENT_CATALOG[0];
  const reasons = ["Özet", "A", "B", "C", "Son hesap satırı"];
  const recommendations = [{ augment, score: 59, grade: "B" as const, reasons }];
  const noop = () => {};
  const common = { offeredIds: [augment.id], pickedAugments: [], scanError: null, scanning: false,
    onScanNow: noop, onPickAugment: noop, onRemovePicked: noop };
  const strip = renderToStaticMarkup(<CardBadges recommendations={recommendations} cards={[{
    slotIndex: 0, rawText: "", matchedId: augment.id, matchedName: augment.nameTr, confidence: 1, centerX: 0.5, titleY: 0.4,
  }]} />);
  const main = renderToStaticMarkup(<AugmentAdvisor {...common} cardCount={3} catalog={[augment]}
    recommendations={recommendations} autoScan={false} lastScan={null} onToggleAutoScan={noop} onSetOfferedSlot={noop} />);
  expect(main).toContain("Son hesap satırı");
  vi.stubGlobal("window", { screen: { availHeight: 720 } });
  try {
    const hud = renderToStaticMarkup(<OverlayView {...common} snapshot={snapshot} threats={analyzeEnemyThreats(snapshot)}
      items={[]} augments={recommendations} direction="AP" onNextStyle={noop} cardsOpen locked={false} onToggleLock={noop} />);
    for (const html of [strip, main, hud]) expect(html).toContain(">59<");
    expect(hud).toContain("Aldım");
    expect(hud).toContain('aria-expanded="false"');
  } finally {
    vi.unstubAllGlobals();
  }
});
