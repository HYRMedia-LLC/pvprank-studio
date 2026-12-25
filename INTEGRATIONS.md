# Integration contracts

This document specifies the first public release of PvPRank Studio.
Only the first section describes services that exist today.
The remaining sections define requirements for Studio and its service partners.

## Existing services

[PvPoke Custom Rankings](https://pvpoke.com/custom-rankings/) accepts and exports cup settings as text.
An explicit species inclusion can override other filters.

[PvPRank](https://pvprank.win/published) hosts public formats and downloadable rankings.
Its [Usage page](https://pvprank.win/usage) reports tournament roster data and results from Zygarden.
PvPRank and Studio use Rust for rankings and must give [equal results](SIMULATION.md#official-rankings) for the same rules and game data.
Studio follows the data commit of PvPRank, which each rankings file gives in the header `x-pvprank-data-commit`.
Studio downloads the PvPoke files of that commit from GitHub and the league lists from pvprank.win. It sends no account data and no cup data.
The two can use different game data until the next check, or while Studio has no connection.

## Files and community formats

Studio can create, analyze, and compare projects without an account or a network connection.
The desktop app and the command line use the same file formats.

| Exchange | Required behavior |
| --- | --- |
| Studio project | A versioned archive contains revisions, experiments, rules, objectives, notes, results, and the inputs required to reproduce each run. |
| Community format | The directory identifies each source, author when available, revision, and game data snapshot. A local copy has a new identity. |
| Ranking files | Studio retains the category, league, source, snapshot, and original order. A ranking alone cannot establish the complete rules. |
| CSV | Exports include the scenario, species and form IDs, movesets, and units. Matrix headers identify the attacker and opponent. |
| Rulesheet and balance report | Each export identifies its revision and snapshot. The report states the analysis mode, assumptions, and limitations. |
| Pokémon GO search string | The preview identifies any eligibility rule that the search cannot express. Roster restrictions remain on the rulesheet. |

Before export, Studio lists the contents of the archive, including private notes.
Project files exclude credentials, account sessions, and permission grants.
An imported project cannot update the original publication until an authorized user links it again.

Studio checks the file version, size limits, paths, and content hashes before import.
A failed import leaves the open project intact.
Unknown rules and missing snapshots prevent a verified replay.
Opening a file never starts a plugin or authorizes a network request. The [game data check](SIMULATION.md#game-data) does not depend on the file.

## PvPoke compatibility

Studio accepts pasted settings and cup files.
It preserves CP and level limits, form IDs, tag filters, league conditions, exceptions, and supported move settings.
A move eligibility filter checks the move pool. A moveset override changes the simulation.

Studio previews eligible forms and explains each difference before import or export.
For example, a Gardevoir ban can also exclude Shadow Gardevoir.
A separate Mega ban still applies when the designer removes that species ban.

For compatible settings, export and reimport must produce the same eligible forms on the same snapshot.
For unsupported conditions, Studio lists the affected rules and offers a complete Studio project.
A partial PvPoke export requires explicit approval and a list of omissions.
A list of eligible species cannot express a point budget for six Pokémon.

## Direct publication to PvPRank

The release requires a supported desktop authorization and publication interface on PvPRank.
The service must support private previews of updates, conflict checks, and a single operation to make an approved revision public.
These requirements do not assume that a desktop API exists today.

Studio opens the system browser for PvPRank sign-in with Discord.
The service checks the account, role, and ownership for each operation.
An Editor can publish their own formats. Admins retain their service permissions.
Studio stores session credentials in the operating system credential manager.
Sign-out clears local access and leaves local projects intact.

| Stage | Required result |
| --- | --- |
| Select | The organizer selects a local revision and a new or linked destination. Studio shows the last published revision. |
| Validate | Studio checks service capabilities, eligibility, team rules, game data, and the public fields. An unsupported rule blocks publication. |
| Stage | PvPRank creates a private candidate and runs its official rankings. The existing public page stays unchanged. |
| Compare | Studio shows differences in eligibility, roster constraints, snapshots, settings, movesets, and ranks. It identifies unavailable comparisons. |
| Preview | The organizer reviews the actual public page and URL. The organizer can include selected balance metrics, matchup distributions, viable species counts, and public notes. |
| Confirm | PvPRank verifies that the preview and destination are current. It publishes the reviewed rules, rankings, and selected report together. |
| Record | Studio saves the format ID, public URL, remote version, ranking set ID, snapshot, and local revision. The organizer can copy the URL. |

The eligibility check covers each form. The roster check covers combinations of six.
It preserves faction membership, type restrictions, group limits, Mega limits, and the order of point costs.
PvPRank keeps the limit names `mega` and `restricted` for its own rules, so Studio refuses a limit with one of these names.
Two rosters can contain only eligible Pokémon and still differ in legality.
Studio compares the actual team rules even if the ranking set ID stays the same.

A different ranking result requires review. A change in rule meaning blocks publication.
Hypothetical game data requires explicit service support and a visible label.
The service receives only the selected publication fields.
It excludes private notes, rejected experiments, and revision history.

A retry uses the same operation ID for the same request.
After a timeout, Studio checks the remote result before it sends the request again.
A failed run leaves the previous publication available.
If the local revision or the remote format changes, Studio shows the differences and requires a new preview.
Local edits never publish automatically.

An update keeps the public URL. A restore submits an earlier revision through the same review.
Unpublication requires separate confirmation and keeps the local history.
An expired session or a service quota prevents the remote operation only.

## Tournament feedback

Studio links each import to the tournament, cup, date, format revision, and source.
It records the sample size, coverage, and time of retrieval.
A refresh replaces duplicate observations from the same event.
An uncertain revision match requires review.

**Party Usage** measures the share of registered rosters of six that contain a form.
**Party Win Rate** measures the results of the players with those rosters.
Neither measure proves which three Pokémon entered battle or which one led.
Studio compares predictions with observations that use the same unit and denominator.
Missing observations stay unknown. Studio keeps observed, curated, and simulated fields separate.

## Optional services and extensions

- **AI assistance.** The designer selects a local model or a remote provider with their own credentials. AI starts disabled.
  The operating system credential manager holds provider keys.
  The designer reviews the data before Studio sends it to a remote provider.
  The assistant can translate briefs, explain results, propose experiments, and draft rulesheets.
  Studio checks proposed rules and runs the simulations locally. The assistant cannot publish.
- **Diagnostics.** Anonymous diagnostics require separate consent. Studio shows the fields before opt-in.
  Reports exclude project contents, file paths, accounts, credentials, and persistent device identifiers.
  The designer can disable reports at any time.
- **WebAssembly plugins.** A versioned interface supports metrics, search strategies, importers, and team rules.
  Each manifest declares its interface version, input types, and requested permissions.
  The host grants only approved capabilities and limits memory and execution time.
  Plugins have no default file, network, credential, or publication access.
  Studio records the plugin version, digest, and settings with the result.
  The release includes a sample matchup metric and a sample roster rule.
- **Updates.** Studio verifies the signed release manifest and package checksum before installation.
  Studio follows the game data of PvPRank without an application update. Each data commit is a separate snapshot. An update never rewrites the inputs of a saved experiment.
