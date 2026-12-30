import type { AbilitySlot } from "../engine/boundSlotState";

export interface AbilitySlotName {
  slot: AbilitySlot;
  nameTr: string;
  nameEn: string;
}

export interface AbilityDictionaryChampion {
  key: string;
  name: string;
  yetenekler: Array<{
    tus: string;
    adTr?: string;
    adEn?: string;
  }>;
}

export interface AbilityDictionary {
  sampiyonlar: AbilityDictionaryChampion[];
}

const CHAMPION_KEY_ALIASES: Record<string, string> = {
  wukong: "monkeyking",
  nunuwillump: "nunu",
  renataglasc: "renata",
  belveth: "belveth",
  chogath: "chogath",
  kaisa: "kaisa",
  khazix: "khazix",
  kogmaw: "kogmaw",
  reksai: "reksai",
  velkoz: "velkoz",
  ksante: "ksante",
};

/** Şampiyon adını/anahtarını yetenekler.json anahtarına dönüştürür. */
export function normalizeChampionKey(championName: string): string {
  const cleaned = String(championName || "")
    .toLowerCase()
    .replace(/&/g, "")
    .replace(/[^a-z0-9]/g, "");
  return CHAMPION_KEY_ALIASES[cleaned] ?? cleaned;
}

/** Aktif şampiyonun Q/W/E/R Türkçe ve İngilizce yetenek adlarını sözlükten çıkarır. */
export function extractChampionAbilities(
  championName: string,
  dictionary: AbilityDictionary
): { championKey: string; abilities: AbilitySlotName[] } {
  const championKey = normalizeChampionKey(championName);
  if (!championKey) return { championKey: "", abilities: [] };

  const champ = dictionary.sampiyonlar.find(
    (c) => normalizeChampionKey(c.key) === championKey || normalizeChampionKey(c.name) === championKey
  );
  if (!champ) return { championKey, abilities: [] };

  const abilities: AbilitySlotName[] = [];
  for (const y of champ.yetenekler) {
    if (y.tus === "Q" || y.tus === "W" || y.tus === "E" || y.tus === "R") {
      abilities.push({
        slot: y.tus,
        nameTr: y.adTr ?? "",
        nameEn: y.adEn ?? "",
      });
    }
  }
  return { championKey, abilities };
}
