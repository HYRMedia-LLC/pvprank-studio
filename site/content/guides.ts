import pkg from "../../package.json" with { type: "json" }

export type Guide = {
  slug: string
  title: string
  summary: string
  sections: {
    title: string
    text?: string
    steps?: string[]
    code?: string
    note?: string
    image?: "setup" | "charm" | "format-preview" | "roster" | "experiments" | "baseline" | "unpin"
    alt?: string
  }[]
}

export const guides: Guide[] = [
  {
    slug: "docs/install",
    title: "Install and update Studio",
    summary: "Check your download, open Willpower Cup, and update the desktop app.",
    sections: [
      {
        title: "Check the package",
        text: "Studio " + pkg.version + " is a development build. Get the [desktop package and checksums](/download) for your computer. Replace `FILE` with the path to the package.",
        steps: [
          "On macOS, run `shasum -a 256 \"FILE\"`. On Windows, run `Get-FileHash -LiteralPath 'FILE' -Algorithm SHA256` in PowerShell. On Linux, run `sha256sum \"FILE\"`.",
          "Compare the result with the SHA-256 checksum for that filename. If the values differ, stop and download the package again."
        ]
      },
      {
        title: "Install on macOS",
        text: "Studio requires a Mac with Apple Silicon. Extract the ZIP. Drag **PvPRank Studio** to the Applications folder. Open the app there."
      },
      {
        title: "Install on Windows",
        text: "The x64 MSI is unsigned. Open the verified MSI and follow the installer prompts. Start **PvPRank Studio** from the Start menu."
      },
      {
        title: "Run on Linux",
        text: "Choose the x64 or ARM64 AppImage for your processor. In the download folder, replace `FILE.AppImage` with the filename.",
        code: "chmod +x \"FILE.AppImage\"\n\"./FILE.AppImage\"",
        note: "If FUSE is unavailable, run `APPIMAGE_EXTRACT_AND_RUN=1 \"./FILE.AppImage\"`."
      },
      {
        title: "Check the first run",
        text: "Select **Willpower Cup** under **Examples** in the sidebar. Studio runs the rankings on your computer. Wait for **Complete** and 334 eligible forms. You can [test the Gardevoir ban](/tutorials/willpower) offline without an account.",
        image: "baseline",
        alt: "Willpower Cup with the original rules and 334 eligible forms in Rankings."
      },
      {
        title: "Choose an appearance",
        text: "Use the menu at the bottom of the sidebar. **System** follows the computer setting. Choose **Light**, **Dark**, or **Catppuccin** to keep a fixed appearance. Studio remembers your choice on this computer."
      },
      {
        title: "Update the app",
        text: "If you have Studio 0.2.0 or earlier, or Studio 0.3.2 or earlier on a Mac with Apple Silicon, install the new package manually. Later releases do not support Intel Macs. In Studio 0.3.0 and later, you can check GitHub for updates from the app.",
        steps: [
          "Save your revision. Select **Updates** in the status bar of an open cup or in the sidebar if shown at startup. Keep **Include prereleases** selected to get development builds.",
          "Select **Check for updates**. Studio looks for the newest compatible package. Read **Release notes** before installation.",
          "Wait for active tasks to finish. Select **Download and install**. Keep Studio open during the download.",
          "On macOS, select **Restart Studio** if available. Otherwise quit Studio and reopen the updated app. On Windows, follow the installer prompts. On Linux, quit Studio and reopen the same AppImage.",
          "Open **Formats & history**. Select your saved revision. Select **Updates** to check the installed version."
        ],
        note: "If no signed update is available for your platform, check the release notes for a package. Update the [CLI](/docs/cli) separately."
      },
      {
        title: "Get new game data",
        text: "Studio follows the game data of PvPRank. You do not install a new version to get it. The desktop app checks at the start and each minute. It downloads the PvPoke files from GitHub and the league lists from pvprank.win. It sends no account data and no cup data. Select **Updates** to see the date and the commit of the data.",
        note: "Studio keeps the last download for work without a connection. If there is none, it uses the built-in copy. New battle rules in PvPoke can need a new Studio version. Studio then shows a warning, because its ranks can be different from PvPRank."
      }
    ]
  },
  {
    slug: "docs/rules",
    title: "Set cup rules",
    summary: "Choose who can enter the cup and check why a specific form qualifies.",
    sections: [
      {
        title: "Create a format",
        text: "Studio opens on **Choose a league**. Select **New format** to return here from a cup.",
        steps: [
          "Select a league. Enter a name for the cup.",
          "Select one or more **Eligible types**. A match on either type is enough. Leave the selection empty to allow all types.",
          "Set **Shadow** and **Mega**. Check the number of eligible forms. To change leagues, select the league name above the format name.",
          "Select **Create format**. Studio ranks the eligible forms. Select **Save revision** to keep the cup on this computer."
        ],
        image: "setup",
        alt: "A Great League cup with Electric, Grass and Water selected. The field has 501 eligible forms."
      },
      {
        title: "Start with an existing format",
        text: "Each project has one entry in **Recent**. Select it to open the latest saved revision and run the rankings. For an older revision, select **Formats & history**, then **Local**. You can also select an example or community cup in the sidebar. For a file or copied text, select **Import rules**.",
        steps: [
          "Select **Duplicate** to make a separate draft. If Studio uses the last run, the copy shows its results and time. Select **Run rankings** for a new run. To keep the revision history, edit the open revision and save a new revision.",
          "In **Cup rules**, select **Rename** to change the name. Use **League** to change the CP limit.",
          "Use **Level cap** to change the default cap of 50. For another level from 1 to 51, open **Rule tools** and select **Advanced**. Enter the level. Select **Apply rules**, then **Close**."
        ]
      },
      {
        title: "Set type and form restrictions",
        steps: [
          "In **Cup rules**, select **Types**. Under **Allow**, select the types that qualify. A match on either type is enough. An empty list permits all types.",
          "Under **Exclude**, select any types to reject. Select **Done**.",
          "Select **Bans**. In **Find or paste Pokémon**, type part of a name. If two forms have the same name, check the ID in parentheses. Select the form or use the arrow keys and press Enter. A ban on Gardevoir also excludes its Shadow and XS forms.",
          "In **Exceptions**, find and select a form such as **Gardevoir (Shadow)**. An exception takes priority over a ban or type filter.",
          "To remove a ban or exception, select the × beside the name. Check **Shadow** and **Mega** before you run the rankings."
        ]
      },
      {
        title: "Add many bans at once",
        text: "**Bans** and **Exceptions** use the same controls. Each step below is one change, so one **Undo** reverses it.",
        steps: [
          "Paste a list in **Find or paste Pokémon**. Separate the names or form IDs with commas, semicolons or line breaks. Studio shows the names that it found. Select a form under **Which form?** or **Did you mean?** for each unclear name. A plain name such as Deoxys means the regular form. To add the rest, select **Include other forms**. Then select **Ban** or press Enter. A name without a match stays in the field.",
          "For one species, type its name. Select the row that ends in **all forms** to include regional and Mega forms. Select **evolution family** to add its evolutions too.",
          "Select **Quick add** for a group such as **Legendaries**, **Legendary Megas**, **Mythicals** or **Ultra Beasts**. The number shows the size of the group. Clear the check box to remove the group. Your own entries and the entries of other groups stay, with two exceptions. The forms go if a larger group contains them. All entries of the group go if you added each one yourself, or if you opened the cup again after you saved it.",
          "Under **Great League ranking**, or the name of your league, select **Top 10**, **Top 25**, **Top 50** or **Top 100**. Studio bans the first forms of the official Overall list of the league. The list comes from PvPRank with the game data. It also works offline and does not change when you add bans. Select **Done**, then **Run rankings**."
        ],
        note: "A ban on a regular form includes its Shadow form, but not its Mega forms. The categories follow the tags in the game data. For example, Necrozma is an Ultra Beast and not a Legendary."
      },
      {
        title: "Set conditions",
        text: "A condition permits or excludes a category, a generation, an evolution stage, an attack or a range of Pokédex numbers.",
        steps: [
          "In **Cup rules**, select **Conditions**. The top line shows how many forms stay.",
          "Open a group such as **Generation**. Each row has a number under **Only** and a number under **No**. The number is the change in the forms that can enter. Select a number to add the condition.",
          "Select two rows of one group under **Only** to permit both, for example Generation 1 and Generation 2. A form must match all the groups that you use. Each row under **No** excludes more forms.",
          "To find an attack or a range, type `Charm` or `1-151` in the search field.",
          "Select the number again or the × beside a condition to remove it. Select **Done**, then **Run rankings**."
        ],
        note: "Before publication, Studio changes the conditions to bans, because PvPRank has no filters. If a ban would exclude other forms, Studio stops and gives their names."
      },
      {
        title: "Set team rules",
        text: "A team rule limits the combination, not the single Pokémon. It does not change a rank.",
        steps: [
          "In **Cup rules**, select **Team rules**. Choose **Six registered** or **Three in battle**.",
          "Set **Each species one time** and **No shared types**.",
          "Select **Add a limit**. Find a Pokémon, a type or a group, and press Enter. Set **At most**, **At least**, **Exactly** or **Between**, and the number. The limit reads as a sentence, for example **Steel: at most 1**.",
          "For a point cup, select **Set a budget**. Set the budget and the cost of each other Pokémon. Select **Add a cost** for each price.",
          "Select **Add a faction** and choose its types. The whole team must fit one faction.",
          "Check the messages in color. Studio tells you if a rule cannot apply, or if no team can obey the rules."
        ],
        note: "Then [check a roster of six](/tutorials/roster) against the rules."
      },
      {
        title: "Check a decision",
        steps: [
          "Open **Rule tools**. In **Eligibility**, enter a **Pokémon**, for example `Shadow Gardevoir`. Select **Explain** to see the decision and its reasons.",
          "Select **Close**, then **Run rankings**. Check the eligible count before you select **Save revision**."
        ],
        note: "A form can qualify on its own and still break a team rule. [Check a roster of six](/tutorials/roster) before you share the rules."
      },
      {
        title: "Combine filters",
        text: "In **Rule tools**, select **Advanced**. The example below requires a Dark type and excludes Shadow forms. It replaces the contents of **Advanced rules (JSON)**. Save any rules you want to keep first.",
        code: '{\n  "eligibility": {\n    "and": [{"type": "dark"}, {"not": {"tag": "shadow"}}]\n  }\n}',
        note: "Select **Apply rules** before you check a form. A move filter checks what a form can learn. To choose what it uses in battle, [set its moves](/docs/rankings)."
      }
    ]
  },
  {
    slug: "docs/rankings",
    title: "Read rankings and matchups",
    summary: "Inspect a battle, change a moveset, and find the opponents that change the result.",
    sections: [
      {
        title: "Run one scenario",
        text: "Select **Run rankings**. Wait for **Complete**. If you see **Out of date**, the table still shows the last run. Studio calculates the same rankings as PvPRank for the same rules and moves. Select **Overall**, **Leads**, **Closers**, **Switches**, **Chargers**, **Attackers** or **Consistency** to see each list.",
        note: "PvPRank gives no rank to a form with a low score in the open league. Studio lists these forms last, without a rank. In a very small cup, a list can have no scores. Studio then names the lists that have scores. A league or an official cup uses its own ranking data, and a custom format uses the data for custom formats. If you change the rules of a league, the change column compares both runs with the method for custom formats, so each change comes from your edit."
      },
      {
        title: "Inspect a loss",
        steps: [
          "In **Rankings**, search by form, type, or attack. Use words in any order. You can also select a type in **All types**. Select a row to see its scores, moves and **Matchups**.",
          "In **Cup rules**, set **Matchup shields** to 0, 1, or 2. Select **Run rankings** to calculate the matchups, **Balance** and **Meta** again. The official rankings include all shield counts, so this setting does not change them.",
          "Select **Losses**. The opponents with the best ranks come first. Select **By rating** to see the hardest losses first. A hard loss has an opponent rating of 700 or more. Choose an opponent to see the raw ratings at 0, 1 and 2 shields. The first value belongs to the form you selected. The higher value wins. Equal values indicate a tie.",
          "Select **Inspect opponent** to examine the other form, or **Back to matchups** to return to the list. Select **Done** to close the details."
        ],
        note: "The ratings can add up to 999. Read both values. For example, Shadow Murkrow loses to Alolan Raichu by 162 to 837 in the original Willpower Cup."
      },
      {
        title: "Find what changes a result",
        text: "In the details of a matchup, select **0 shields**, **1 shield** or **2 shields**. Studio plays the matchup again with all permitted moves, all baits and each order of the charged moves. The first sentence tells you if one of them changes the winner.",
        steps: [
          "Read **How you play** and **How they play**. **Simulator's choice** is the order that the matchups use. Each other row sets the charged move to use while the other side has shields, and the move to use after that. The row shows one move if they are the same. The best order for that side comes first. Select a row to use its order.",
          "Read the grid of baits. **Selective** is the setting of the matchups. With **Always works**, the opponent also shields each bait. Select a cell to use these baits.",
          "Read **Your moves** and **Their moves**. The first rows change the winner. The range **with other play** gives the lowest and the highest rating over all baits and all orders of the charged moves. **Beats** counts the movesets of the other side.",
          "Select a row to use its moves. The order of that side then goes back to **Simulator's choice**. This does not change the cup. To keep the moves, [set them for the form](/docs/rankings).",
          "Select **Back to matchup** to return to the ratings."
        ],
        note: "Each number is the rating of the form that you selected. Above 500 is a win. For a form with a very large number of movesets, such as Mew, Studio changes the moves of one side at a time."
      },
      {
        title: "Compare a group",
        text: "Open **Matchups**. Each row is a Pokémon, and each column is an opponent. A cell gives the rating of the row. A filled triangle is a hard win or a hard loss. **W–T–L** counts the wins, ties and losses.",
        steps: [
          "Set **Shields** to 0, 1 or 2. This changes only this tab.",
          "Under **Group**, choose **Top 12**, **Top 24** or **Top 48**. To use your own group, paste the names in **Find or paste Pokémon**. Set **Opponents** in the same way.",
          "Select a cell or press Enter on it to see the battle. Use the arrow keys to move. Select a column heading to sort."
        ]
      },
      {
        title: "Test a core",
        steps: [
          "In **Matchups**, tick up to three Pokémon. For two or three, the **Best of** row shows the best result of the core against each opponent.",
          "Read **Core** below the grid. It lists the open opponents, which no member beats, and counts them at each shield count.",
          "Under **Beat the most of them**, select a Pokémon to add it to the core. Without a core, select one of the pairs with the fewest open opponents. Studio leaves out Pokémon that break one of your team rules, and tells you when a core breaks a rule or the cup has no legal team. It tests each rule by itself, so use **Check roster** for the full team.",
          "Select **Show less** to see more rows of the grid. Select **Show more** to see the advice again."
        ],
        note: "Each number is one battle between two Pokémon. It is not a team win rate."
      },
      {
        title: "Test a different moveset",
        steps: [
          "Open **Compare**. Select **Pin current run** to keep this result as the baseline for several tests. Opening a saved revision keeps the pin. Creating a new format clears it.",
          "In **Rankings**, select a form. Select **Choose moves** or **Edit fixed moves**.",
          "Choose a **Fast move** and one or two charged moves. Select **Apply**, then **Run rankings**. Only this form gets the fixed moves.",
          "Open **Compare**. Check **Before** and **Now**. Select a form present in both runs, then select **Flips** to see where the winner changed."
        ],
        note: "To restore move selection by the engine, select **Edit fixed moves**, then **Use automatic moves**. Run the rankings again."
      },
      {
        title: "Return to recent runs",
        text: "In **Compare**, select **Use recent runs**. **Previous** shows the last run with different rules. **Current** shows the latest run. **Rule changes** lists the differences. If you change only the name or the shields, Studio keeps the same comparison. Select a **Left** row to see the details of that form before the change.",
        note: "If you have only one result, change a rule or a move and select **Run rankings**. A form must appear in both runs for **Flips** to be available."
      },
      {
        title: "Inspect the simulated field",
        text: "Open **Meta**. It shows the last round, and tells you whether the field settled, repeated, or remained unresolved. Select **Start** to see equal weights. Use **Next** to see how the model shifts weight toward forms that beat the previous field.",
        note: "The original Willpower Cup remains unresolved after 50 rounds. These percentages describe a simulated field. [Balance](/docs/balance) gives each measured form equal weight."
      }
    ]
  },
  {
    slug: "docs/balance",
    title: "Check cup balance",
    summary: "Find one-sided battles, inspect counters, and compare proposed rule changes.",
    sections: [
      {
        title: "Read the three targets",
        text: "Run the rankings and open **Balance**. Lower values are better. The targets measure the strongest 200 eligible forms, because weak forms rarely enter a team. A smaller cup counts every form. If a message says that the cup has no legal team, change the rules first. These experimental targets cannot establish team balance."
      },
      {
        title: "How often is a battle one-sided?",
        text: "**Hard pairs** measures the share of matchups with a winning rating of at least 700. The goal is 45% or less. The count excludes battles between identical forms."
      },
      {
        title: "Which form limits the field?",
        text: "**Peak pressure** rises when a form wins often, wins decisively, and has few counters. The goal is 50% or less. Select a form under **Highest pressure** to see the battles that it loses. A counter must beat that form and score at least 45% of the possible points across the measured forms."
      },
      {
        title: "How severe are counter cycles?",
        text: "In a cycle, A beats B, B beats C, and C beats A. **Cycle exposure** uses the weakest win in each cycle and zero for other groups of three. The goal is 4% or less. The examples under **Counter cycles** use the highest-ranked forms. Select a pair to check both ratings."
      },
      {
        title: "Does the shield count change the result?",
        text: "The measures use the count in **Matchup shields**. Select **Compare 0, 1 and 2 shields** to see the measures at each count. A cup can meet the targets at one count and miss them at another."
      },
      {
        title: "Test an alternative",
        steps: [
          "Select **Save revision** to keep the original rules. In **Optimize**, set the maximum number of edits. Add the Pokémon that must stay to **Never ban**. Turn on **Keep Shadow forms** if the cup needs them. Select **Test changes**. Studio uses the current rankings if they match the draft exactly. Otherwise, it ranks the draft first. Then it tests combinations of edits. An edit bans a species, bans all Shadow or Mega forms, or admits one form by exception. Studio keeps your types and bans and adds at most three exceptions.",
          "Read the first alternative. If a result meets all three targets, Studio puts the one with the fewest edits first. If not, the first result gives the most for its number of edits. Its name is **Best** only if it meets more targets. Check the forms and species that remain. Use **Previous**, **Next**, or the alternative menu to compare results. **Effect of each edit** shows what each edit adds. **Alternatives** shows all results in one table.",
          "Select **Try & rank** for one alternative. In **Balance**, read **Change** in percentage points. Check individual ranks in **Compare**.",
          "Select **Save revision** to keep the change. To reject it, select **Undo**, then **Run rankings**."
        ],
        note: "If no change is worth its edits, Studio tells you to keep the current rules. The search covers a subset of possible edits. **Stop search** finishes the current step and keeps completed tests. [Try the Willpower search](/tutorials/optimize) to see what a lower score can cost."
      }
    ]
  },
  {
    slug: "docs/projects",
    title: "Save and share projects",
    summary: "Keep the original rules, test a branch, and choose an export for another organizer.",
    sections: [
      {
        title: "Make a branch",
        steps: [
          "Select **Save revision** to keep the original draft on this computer. Open **Formats & history**. In **Local**, find the cup by name or revision ID.",
          "Select the revision you want to change. Edit the rules. Select **Run rankings**, then **Save revision**.",
          "Open **Formats & history** again. Check the parent ID under the new revision. To test a different idea, open the same parent and save another edit."
        ],
        note: "A project can hold 256 revisions across all branches. If you reach the limit, use **Save as new project** for the next edit."
      },
      {
        title: "Delete a format",
        steps: [
          "To keep a copy, export the project first.",
          "Under **Recent**, right-click the format. On macOS and Windows, select **Delete format** in the menu. On Linux, Studio shows the confirmation at once. You can also open the format and select **Delete** next to **Duplicate**. Studio shows the number of revisions that it will remove.",
          "Select **Delete format**. Studio removes all revisions and branches of the format from this computer. It does not change a format on PvPRank."
        ],
        note: "You cannot undo a deletion. In the CLI, `delete ID` removes the format that contains that revision."
      },
      {
        title: "Continue unsaved work",
        text: "Studio keeps unsaved changes on this computer. The heading shows **Unsaved changes** until you save a revision. If you quit Studio or it stops, the next start opens the same rules. If you open another format, select **Undo** in the message to return."
      },
      {
        title: "Move a project to another computer",
        steps: [
          "Save the draft you want the other organizer to open. Select **Formats & history**, then **Export** and **Studio project**.",
          "Share the JSON file. It includes every saved branch, the rules, and the game data of the revisions. It excludes calculated rankings, account data, and publication links.",
          "On the other computer, select **Formats & history**, then **Import rules**. Select **Choose a file**. Studio assigns new revision IDs and keeps the parent links.",
          "Wait for **Complete**. Studio calculates the rankings on this computer."
        ],
        note: "Studio accepts files up to 64 MiB. The revisions of one format can use different game data. If Studio does not support the engine or the method of a revision, install the newest version. If a checksum fails, request an unchanged copy."
      },
      {
        title: "Share only the rules or results",
        text: "In **Formats & history**, select **Export**. Choose **Rulesheet** for a page with each rule in words, ready for the players, or **Balance report** for the rules and one-on-one results. **Rankings CSV** and **Matrix CSV** use rank order. For both files and the balance report, Studio runs an analysis only if the last result is missing or does not match the current draft. The rankings file also marks Elite TM and legacy moves. In the matrix, read the attacker row against the opponent column.",
        note: "For **GO search**, select **Copy search** and paste the text in Pokémon GO. Read the warnings below it. Verify each form and roster in Studio."
      },
      {
        title: "Exchange rules with other tools",
        text: "In PvPoke Custom Rankings, select the check box Use League Default Movesets. Use a level cap of 50 or less and at most 100 move overrides. Studio reads each type of PvPoke filter.",
        steps: [
          "To import the settings into Studio, select **Import rules**. Paste the settings and select **Import**, or select **Choose a file**.",
          "To export from Studio, open **Formats & history** and select **Export PvPoke JSON**. The file always has the low performer filter on, because PvPRank gives no rank to these forms. Studio stops if the export would omit a rule."
        ],
        note: "For PvPRank, follow the [Nightfall Cup import](/tutorials/import). Use a format file with rules. A rankings download contains scores only."
      }
    ]
  },
  {
    slug: "docs/publish",
    title: "Publish a new format",
    summary: "Check the rules offline, then review the official PvPRank rankings before you publish.",
    sections: [
      {
        title: "Prepare a local revision",
        text: "You can stop after the local checks. Online publication requires a PvPRank Editor account and a service that supports Studio connections and private drafts.",
        steps: [
          "Run the rankings. Open **Publish**. Check the cup name, eligible forms, and roster limits.",
          "If Studio lists required changes, review them before you select **Apply team rules**. PvPRank always needs one form of each species, a limit for Mega and Primal Pokémon, and a name for each limit. This changes your local draft and keeps the rankings. PvPRank does not accept `mega` or `restricted` as the name of a limit. If you used one of them, change it in **Team rules**.",
          "Select **Save revision locally** if shown. If the rankings are out of date, select **Run rankings**."
        ],
        note: "If the service is unavailable, [export a rulesheet](/docs/projects) for your event. If PvPRank cannot hold a rule, Studio names the rule and offers **Export rulesheet**."
      },
      {
        title: "Stage a private draft",
        text: "Staging sends the cup name, eligibility rules, and team rules to PvPRank. It uses one ranking run from your quota. Your local history, simulation settings, and rankings stay on your computer.",
        steps: [
          "Select **Sign in with Discord**. Enter the Studio code in the PvPRank browser window. Approve only a request you started.",
          "Select **Check connection**. Verify the account name. Access lasts 30 minutes for one new format.",
          "Select **Stage private draft & rank**. Use **Refresh status** to check the official run. The draft stays private during the run."
        ]
      },
      {
        title: "Review the public result",
        text: "PvPRank chooses its own moves and battle settings. Studio blocks publication during an active ranking run or if the eligible forms differ. If the remote draft or the game data changes, select **Refresh status** and review it again.",
        steps: [
          "Check the rank and move changes. If your local run used the ranking data of a league or an official cup, Studio shows no changes, because PvPRank ranks a published format as a custom format. Review any eligible forms below the Leads cutoff. Select **Preview official rankings** to inspect the official result.",
          "Enter a **Public URL ending**. Select **Review publication**. Check the account, revision, ranking set, and URL.",
          "Publication lets anyone view and download the format. Select **Confirm publication** only when you are ready to share it. Otherwise, select **Cancel**.",
          "After publication, select **Open public page**. Use **Manage format on PvPRank** to change or unpublish the format."
        ],
        note: "**Disconnect** clears access in Studio. Your browser keeps its own session."
      }
    ]
  },
  {
    slug: "docs/cli",
    title: "Use the command line",
    summary: "Repeat a desktop analysis with the bundled examples and save the evidence as JSON.",
    sections: [
      {
        title: "Open the CLI folder",
        text: "Download the [CLI package](/download) for your platform. Extract it and keep the `examples` folder beside the executable. Open a terminal in that directory. On Windows, replace `./pvprank-studio` with `.\\pvprank-studio.exe`.",
        code: "./pvprank-studio --help",
        note: "The CLI and desktop app share the local library. To use a separate library, set `PVPRANK_STUDIO_HOME` before you start either client."
      },
      {
        title: "Reproduce the Gardevoir test",
        text: "The first command writes a report for 334 forms. The comparison adds both Gardevoir forms with Charm. Look for `gardevoir_shadow` with a `newRank` of 20.",
        code: "./pvprank-studio analyze examples/willpower.json --matrix > baseline.json\n./pvprank-studio compare examples/willpower.json examples/charm.json",
        note: "Keep `source` and `draft` with the report. They identify the engine, game data, method, and inputs. Both axes of `report.matrix` follow `report.rows`."
      },
      {
        title: "Check a rule and export a rulesheet",
        text: "Use a draft as input. The first command explains the ban. The second writes a Markdown file. Use `-` in place of a file to read JSON from standard input.",
        code: "./pvprank-studio explain examples/roster.json gardevoir\n./pvprank-studio export rulesheet examples/roster.json > rules.md",
        note: "An exit code of 0 means that the command wrote its result, 1 that it failed, and 2 that the arguments are wrong. `check-roster` also gives 0 for an illegal team, so read `legal` in its result."
      },
      {
        title: "Add bans to a draft",
        text: "The first command bans two groups and one named form. The second bans the first ten forms of the official Great League list. Each command writes a new draft and does not change the file. An unclear name stops the command and lists the possible forms. Add `--exceptions` to change the exceptions.",
        code: "./pvprank-studio quick-add examples/willpower.json --group legendary,mythical --names \"Shadow Machamp\" > banned.json\n./pvprank-studio quick-add examples/willpower.json --top 10 > top.json"
      },
      {
        title: "Import and save Nightfall Cup",
        text: "The first command adds a local revision. The second lists saved revisions. Use `history ID` with the revision ID to print that draft.",
        code: "./pvprank-studio import-pvprank examples/pvprank.json --save\n./pvprank-studio history"
      },
      {
        title: "Check the game data",
        text: "The CLI asks PvPRank for new game data before each command that uses it. The command `data` gives the commit, the date, and the digest. If `sameRanks` is `false`, the ranks can be different from PvPRank and you need a new Studio version. The value `null` means that Studio did not compare the ranks.",
        code: "./pvprank-studio data",
        note: "Without a connection, the command uses the last good data and gives the reason on standard error. The result stays on standard output. Set `PVPRANK_STUDIO_OFFLINE=1` to prevent the check and use the built-in copy."
      },
      {
        title: "Test changes offline",
        text: "Use `optimize` to compare proposed edits. The output includes the original balance, the trials, the effect of each edit, and the stop reason. If the cup has no legal team, `problem` tells you why. Add `--max-edits`, `--never-ban`, or `--keep-shadows` to limit the search. Use `shields` to get the balance at 0, 1, and 2 shields. Use `core` with `--names` to list the opponents that a core does not beat. Use `prepare-pvprank` to check the rules locally without sending a draft.",
        code: "./pvprank-studio optimize examples/willpower.json > trials.json\n./pvprank-studio prepare-pvprank examples/willpower.json"
      }
    ]
  },
  {
    slug: "tutorials/willpower",
    title: "Lift the Gardevoir ban",
    summary: "Add both Gardevoir forms to Willpower Cup and see how one move changes the winner.",
    sections: [
      {
        title: "Save the original cup",
        text: "Select **Willpower Cup** under **Examples**. Select it again to reset the example.",
        steps: [
          "Wait for **Complete**. Check that the cup has 334 eligible forms, a 1,500 CP limit, and one matchup shield.",
          "Select **Save revision**. Open **Rule tools**. Enter `Gardevoir` in **Pokémon** and select **Explain**. The ban excludes Gardevoir.",
          "Select **Close** to return to the cup."
        ]
      },
      {
        title: "Rank both forms with Charm",
        steps: [
          "In **Cup rules**, select **Gardevoir example**. Set **Gardevoir forms** to **Both**. Set **Gardevoir fast move** to **Charm**.",
          "Select **Run rankings**. The field grows to 336 forms. Search for `gardevoir`. Shadow Gardevoir has rank 20 and regular Gardevoir has rank 32.",
          "Select **Save revision**. Select **Gardevoir (Shadow)**. Check that its charged moves are Synchronoise and Triple Axel."
        ],
        image: "charm",
        alt: "Gardevoir (Shadow) at rank 20 with Charm, Synchronoise, and Triple Axel in a field of 336 forms."
      },
      {
        title: "Compare the two fields",
        steps: [
          "Under **Matchups**, search for `murkrow`. Select **Murkrow (Shadow)**. Shadow Gardevoir wins by 778 to 221.",
          "Close the details with **Done**. Open **Compare**. If a run is pinned, select **Use recent runs**.",
          "Check that **Previous** has 334 forms and **Current** has 336 forms. Both Gardevoir rows show **New**."
        ],
        note: "To keep the Charm result for several tests, select **Pin current run**. Select **Use recent runs** to return to this comparison before the next step.",
        image: "unpin",
        alt: "Compare shows 334 forms before the change and 336 after it. Both Gardevoir forms are new."
      },
      {
        title: "Reverse the matchup",
        steps: [
          "In **Gardevoir example**, change only the fast move to **Confusion**. Select **Run rankings**.",
          "Open **Compare**. Shadow Gardevoir drops from rank 20 to rank 155. Select its row and open **Flips**.",
          "Find **Murkrow (Shadow)** again. Shadow Gardevoir now loses by 248 to 751."
        ],
        note: "The same 336 forms qualify in both runs. [Open the saved Charm revision](/docs/projects) to test the matchup with a different shield count."
      }
    ]
  },
  {
    slug: "tutorials/import",
    title: "Import Nightfall Cup",
    summary: "Preview a PvPRank format file, check the roster limits, and rank a local copy.",
    sections: [
      {
        title: "Get the rules",
        text: "Save the [Nightfall Cup JSON file](/examples/pvprank.json) as `pvprank.json`. If your browser displays the JSON, save the page as a JSON file. The remaining steps work offline.",
        steps: [
          "In Studio, select **Formats & history**. Open **PvPRank**.",
          "Select **Import PvPRank JSON** and choose the file. The preview shows **Nightfall Cup**. Your current draft stays open behind it."
        ],
        note: "If the import fails, check that the file contains rules. A rankings download cannot recreate the cup."
      },
      {
        title: "Check the preview",
        text: "Look for Dark and Ghost as the allowed types. The cup excludes Fairy types and bans Umbreon. Machamp is an exception. The roster must include one to three Ghost types. Machamp costs 2.5 of the eight available points.",
        image: "format-preview",
        alt: "Nightfall Cup preview with a Ghost limit, an eight-point roster budget, and a cost of 2.5 points for Machamp."
      },
      {
        title: "Calculate local rankings",
        steps: [
          "Select **Open local copy**. The cup name changes to Nightfall Cup.",
          "Wait for **Complete**. Check for 160 eligible forms and 12,720 matchups.",
          "Select **Save revision**. Open **Formats & history** to find Nightfall Cup under **Local**."
        ],
        note: "For a live format, open **PvPRank** and select **Browse public formats**. You can also enter a public format link or slug and select **Preview**. Studio uses the ranking method of PvPRank. A published list can differ if its moves are different or if the game data changed after the publication."
      }
    ]
  },
  {
    slug: "tutorials/roster",
    title: "Fix an illegal roster",
    summary: "Replace two Pokémon to meet the point budget and the Shadow limit. Then select a legal team.",
    sections: [
      {
        title: "Load the roster rules",
        steps: [
          "Select **Willpower Cup** under **Examples**. Wait for 334 eligible forms.",
          "Open **Rule tools** and select **Advanced**. Select **Load example**. The example sets a six-point budget, permits one Shadow form, and requires a Psychic type in the selected three.",
          "Select **Apply rules**. Check the new count of eligible forms. Leave the last rankings in place for this test."
        ]
      },
      {
        title: "Find the violation",
        steps: [
          "Open **Roster**. Select **Use top six from last run**. Studio fills both fields and selects the first three forms.",
          "Select **Check roster**. Studio shows **Illegal roster** · **Points 8**. Each Dark type costs 2 points, so the roster is over the budget of 6. It also has three Shadow forms. The last message is: The selected team must include at least 1 Psychic-type Pokémon. No matches among Muk (Alolan), Annihilape, Annihilape (Shadow)."
        ],
        image: "roster",
        alt: "The roster costs eight points and has three Shadow forms. The selected three have no Psychic type."
      },
      {
        title: "Add Metang and Medicham",
        text: "Metang and Medicham are Psychic types and cost no points. They replace Sableye (Shadow) and Murkrow (Shadow) on the roster.",
        steps: [
          "In **Registered roster of six**, enter `muk_alolan,annihilape,annihilape_shadow,murkrow,metang,medicham`. In **Selected three (optional)**, enter `muk_alolan,annihilape,metang`.",
          "Select **Check roster**. The result changes to **Legal roster** · **Points 4**.",
          "Select **Close**, then **Run rankings** to apply the new eligibility rules to the field."
        ],
        note: "To check only the registered six, clear the selected three before you select **Check roster**."
      }
    ]
  },
  {
    slug: "tutorials/optimize",
    title: "Test a rule change",
    summary: "Compare the best Willpower Cup result with the original field before you keep the edits.",
    sections: [
      {
        title: "Record the starting values",
        steps: [
          "Select **Willpower Cup** under **Examples**. Wait for 334 eligible forms.",
          "Select **Save revision**. Open **Compare**. If a run is pinned, select **Use recent runs**.",
          "Open **Balance**. The original cup meets one of the three targets. Hard pairs account for 50.83% of matchups between the strongest 200 forms. Peak pressure is 46.89% and cycle exposure is 5.06%."
        ]
      },
      {
        title: "Inspect the best result",
        steps: [
          "Open **Optimize** and select **Test changes**. Let the search finish. Studio reports that no result with up to 10 edits meets all three targets.",
          "Read the first alternative. Its 4 edits ban all Shadow forms, Pawniard, Hoopa, and Mienshao. The Dark, Psychic, and Fighting types stay the same.",
          "Check the species count. The new cup keeps 213 of the original 217. The other alternatives show the best result for each number of edits."
        ],
        note: "For this result, let Studio finish every test. If you select **Stop search**, you see only the alternatives that Studio has completed."
      },
      {
        title: "Decide which rules to keep",
        steps: [
          "Select **Try & rank** on the first alternative. Studio opens **Balance**. Wait for **Complete**.",
          "Compare **Previous** and **Current**. Peak pressure falls to 43.58% and cycle exposure to 4.49%. Hard pairs rise to 52.93%. Hard pairs and cycle exposure stay above their targets, because the three types beat each other by wide margins. To close these gaps, change the types.",
          "Open **Compare** to check which forms left. If you need to keep Shadow forms, select **Undo**, then **Run rankings**. To keep the edits instead, select **Save revision**."
        ],
        image: "experiments",
        alt: "Balance compares the original cup with the revised rules. The revised cup meets one of the three targets."
      }
    ]
  }
]
