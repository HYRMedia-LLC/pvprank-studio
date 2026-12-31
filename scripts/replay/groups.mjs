// The scene groups of the desktop replay. The longest groups are first, so that a parallel run ends sooner.
import { alternates } from "./alternates.mjs"
import { balance, searchOptions, trialFocus } from "./balance.mjs"
import { ban, comparison, search } from "./compare.mjs"
import { imports } from "./imports.mjs"
import { leagueBan, leagues, megaLeagues, openCup } from "./league.mjs"
import { matchups } from "./matchups.mjs"
import { project } from "./project.mjs"
import { publish } from "./publish.mjs"
import { navigation, rankings } from "./rankings.mjs"
import { reference } from "./reference.mjs"
import { revisions } from "./revisions.mjs"
import { conditions, teamRules } from "./rules.mjs"
import { appearance, creation, quickAdd } from "./start.mjs"
import { tools } from "./tools.mjs"

/** @type {Record<string, () => void>} */
export const groups = {
  revisions, matchups, alternates, leagues, "mega-leagues": megaLeagues, conditions, comparison, creation, navigation, "quick-add": quickAdd, imports, tools,
  "search-options": searchOptions, "team-rules": teamRules, project, "league-ban": leagueBan, rankings,
  "trial-focus": trialFocus, "open-cup": openCup, ban, balance, publish, search, appearance, reference
}
