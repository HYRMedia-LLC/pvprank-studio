# Install and navigate

An organizer can find the desktop app, CLI, and instructions for each platform.

## Sub-features

- `release` checks the desktop and CLI packages and checksums.
- `navigation` checks the guide lists, phone menu, and missing page.

## How to get to it (user POV)

Use the version badge, **Download Studio**, or **Download**. Select **Docs** or **Tutorials** in the header or footer. On a phone, open **Menu**.

## Driving it with Playwright

Preconditions: The site build passes the doctor check. GitHub has the release.

- Run `node site/check.mjs --release`. Check the ten links in `web/links.json` against the release. Each platform has an app and a CLI archive. Check the checksum list and its signature.
- Open **Installation guide**. Expect the checksum procedure and an unsigned Windows notice.
- Use **Menu** and press Escape. Reopen it and select **Docs**, then **Tutorials**. Check each guide URL and the matching title.
- Open `/docs/missing`. Expect HTTP 404. Use **Go to overview** to return home.

## Gotchas

Release metadata cannot prove that an installer works. Use the platform checks in VERIFICATION.md for a release.
