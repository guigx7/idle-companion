# Formula coverage (ruleset `li-1`)

Paths are relative to the wiki. Exact rules have unit tests against published examples in `formulas.rs`.

| Rule | Source | Status |
|---|---|---|
| Screen scale by level | `/formulas/atributos-por-nivel#escala` | exact |
| Quality and refine on attributes, square-root group | `/formulas/drops#letras` | exact, confirmed live |
| Band strength | `/sistemas/qualidade#faixas` | exact |
| Damage through resistance, penetration | `/formulas/dano#resistencia` | exact |
| Talent points by level | `/sistemas/arvores#pontos` | exact, confirmed live |
| Talent gates, stance/apex exclusivity, feats | `/sistemas/arvores` | exact; feats with unknown counters stay blocked |
| Refine chance, pity, level loss, cost | `/sistemas/craft#refinar` | exact expectation (Markov chain); worst case only up to +7 |
| Merge, melt, raise | `/sistemas/craft` | exact |
| XP share above the zone | `/sistemas/cacada` | exact |

## Estimates (product heuristics, labelled in the app)

- **Damage and endurance of a champion**: attacks, abilities and items from the sheet, calibrated with observed damage shares when available. Rotations, movement, healing and conditional effects are ignored.
- **Objective weights** between damage and endurance: XP, gold and loot 0.75; bosses 0.70; balanced 0.55; AFK 0.30. They order advice; they are not game rules.
- **Gear threshold**: 3 %, the same the game uses for its own suggestions. Replacing an item whose effect is not computed: 10 %. Zone change: 10 %, and only between zones measured for at least 15 minutes near the same level (or estimated from one that was).
- **Yasuo and Yone** (`/campeoes/yasuo`, `/campeoes/yone`): doubled critical chance, excess as attack damage and critical Q are exact. Q (and Yone's W) cooldown between the published start and minimum is assumed linear in attack speed.
- **Pace out of focus**: XP difference between team updates at most 5 minutes apart. Gold and kills stay unknown. Dropped when the game's own report covers the same time.
- **Talent order**: beam search (24) over legal purchases. Unconditional effects are computed, assuming a partial rank gives the share already paid. Path and key-node weights break ties.
- **Unmeasured zones**: a range between "travel dominates" (same kill rate) and "fighting dominates" (rate falls with monster toughness).

## Not computed

Item passives and actives, conditional talents, gems beyond the attributes already on the item, mana flow, buffs, team synergies.
