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
CodeQL default setup must stay off. While it is on, GitHub rejects the results of the [CodeQL workflow](.github/workflows/codeql.yml). The script turns default setup off, and the check reports it as drift if it is on.

To move from default setup to the workflow, do these steps in this order:

1. Turn off default setup:
   `gh api -X PATCH repos/HYRMedia-LLC/pvprank-studio/code-scanning/default-setup -f state=not-configured`
2. Merge the pull request that adds the workflow. Its pull request run must upload results for the three languages. The push to `main` then runs the workflow on `main`.
3. Make sure that each of the three jobs on `main` uploads its results. This command must show `/language:actions`, `/language:javascript-typescript`, and `/language:rust`:
   `gh api "repos/HYRMedia-LLC/pvprank-studio/code-scanning/analyses?ref=refs/heads/main&tool_name=CodeQL" --jq '.[] | select(.analysis_key | startswith(".github/workflows/codeql.yml")) | .category'`
4. Apply the settings with `node scripts/github-settings.mjs`. This applies the `code_scanning` rule of the main ruleset.

If you apply the rule before the workflow uploads results, CodeQL results do not arrive, and the rule can block each pull request.

<!-- Fork pull request check for #25. Do not merge. -->
