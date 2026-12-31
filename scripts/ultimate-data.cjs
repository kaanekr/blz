// Local Meraki snapshot (25.08). Estimates only, never live spell values.
const db = require(require("node:path").resolve(process.argv[2] || "meraki_champions.json"));
const profiles = {};
for (const [key, c] of Object.entries(db)) {
  const profile = profiles[key.toLowerCase()] = {};
  for (const slot of "QWER") {
    const spell = c.abilities[slot]?.[0];
    if (!spell) continue;
    const effects = spell.effects || [];
    const text = effects.map(e => e.description).join(" ");
    if (slot === "R") {
      profile.flags = {
        global: /all (targetable )?enemy champions/i.test(text),
        targeted: spell.targeting === "Unit",
        execute: /\bexecutes?\b/i.test(text),
        copy: /copy of their ultimate/i.test(text),
        form: /switches between|access to (its|her|his) .*abilities/i.test(text),
        save: /invulnerable|resurrect|cannot die|prevent.*death/i.test(text)
      };
    }
    const damage = effects.flatMap(e=>e.leveling || []).filter(l =>
      /damage/i.test(l.attribute) && !/monster|minion|reduction|cap|increase|per (tick|sphere|mine)|ratio|reduced/i.test(l.attribute)
      && l.modifiers?.some(m=>m.units[0]==="" && m.values.some(v=>v>0)));
    const low = damage.find(l=>/minimum/i.test(l.attribute));
    const high = damage.find(l=>/maximum/i.test(l.attribute));
    const regular = damage.find(l=>/^total /i.test(l.attribute)) || damage.find(l=>!/^maximum/i.test(l.attribute));
    const selected = low && high ? [low,high] : [regular || high].filter(Boolean);
    if (selected.length) profile[slot] = selected.map(l=>l.modifiers
      .filter(m=>["","% AP","% AD","% bonus AD"].includes(m.units[0]))
      .map(m=>[m.units[0],m.values]));
  }
}
require("node:fs").writeFileSync("src/data/generated/ultimateProfiles.json",JSON.stringify(profiles));
