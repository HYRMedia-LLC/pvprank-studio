# Contribute to Studio

1. Check the [roadmap](ROADMAP.md) for the affected workflow.
2. Describe a reproducible case in an issue. Use the form for a bug, a ranking difference, or a feature.
   Remove credentials, private notes, and player identifiers.
3. Create a branch from `main`. Keep one observable change in each pull request.
4. Test the change with the relevant [verification cases](VERIFICATION.md).
5. Document the inputs, the expected result, and the observed result. Include a small fixture when possible.
6. Open a pull request ready for review. Complete the template. List the checks you ran and any checks you could not run.

For a ranking difference, include the data revision, cup rules, movesets, IVs, shields, and starting energy.
For a team result, include the selection policy, battle policy, and seed.
Use original or redistributable fixtures. Keep required license notices with each contribution.
Do not use a live tournament for a publication test.

Report a vulnerability privately. See the [security policy](SECURITY.md).
All participants follow the [code of conduct](CODE_OF_CONDUCT.md).

## Merge a pull request

A pull request merges into `main` as one squashed commit. The pull request title becomes the commit title.
Before the merge, the **Studio checks passed** check must pass, and all conversations must be resolved.
CodeQL scans each pull request, including a pull request from a fork. A new alert of high or higher security severity, or a new error, blocks the merge.
A maintainer approves each workflow run for a pull request from a fork when the author or the person who started the run is outside the organization.

## Change the repository settings

The files in [.github/settings](.github/settings) record the rulesets, Actions permissions, labels, and repository options.
Change a file in a pull request. After the merge, a maintainer with admin access applies it and checks the result.

```sh
node scripts/github-settings.mjs
node scripts/github-settings.mjs --check
```

The check reports each live setting that differs from the files. A ruleset that is not in the files is also drift.
Workflows can use only GitHub actions and `Swatinem/rust-cache`, pinned to a full commit SHA.
Dependabot proposes updates each month. Update the Rune, effect-rune, and `pvpoke-rust` pins by hand.
