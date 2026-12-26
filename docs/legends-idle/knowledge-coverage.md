# Knowledge coverage

Source: `https://wiki.legendsidle.lol` (robots allow; sitemap). Requests: up to 3 at a time, 150 ms apart, generic user agent. Any failed page aborts the sync.

Real sync on 2026-12-26: version `c86fb4b1a4fd`, 34.8 s, no parser errors.

| Kind | Found | Read | Fully computable | Notes |
|---|---|---|---|---|
| Champions | 19 | 19 | 19 | growth and ability damage; conditional terms kept as text |
| Items | 259 | 259 | 43 | the other 216 have a passive/active or an unmodelled attribute: attributes are used, the rest is listed as "fora da conta" |
| Zones | 18 | 18 | 18 | yields per champion at both ends of the range |
| Talent trees | 19 | 19 | 19 | structure, costs, gates and feats; effects see formula coverage |
| Monsters | 25 | 25 | text | combat data comes from zone pages |
| Systems / formulas | 25 / 5 | 25 / 5 | text | craft tables are extracted into the `rules` entity |

Attributes read as text only: mana per 5 s, base health and mana regeneration, heal and shield power, adaptive force, health per 5 s.

"Fully computable" for champions, trees and zones means the structure the calculators need was found, not that every effect is simulated.
