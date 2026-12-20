---
status: accepted (built)
---

# An opt-in update notice that links to the release page

Nothing told a user that a newer Open Auto Filter was out. The plugin now has an **Updates** menu in the top bar, after the preset menu, with the same design as Open Bass Pedalboard's (its ADR 0051, where the research is): an opt-in, once-a-day check of a small `latest.json` attached to each release, shown as a link to the release page.

## What was built

- **`src/update_check.rs`**, copied from the pedalboard with this repository's URLs: it reads `https://github.com/hamelatoire-plugins/open-auto-filter/releases/latest/download/latest.json`, and falls back to the GitHub REST API's `releases/latest` only on a 404 (releases made before this change have no `latest.json`). A release URL is accepted only if it starts with `https://github.com/hamelatoire-plugins/open-auto-filter/`, so a bad file can't send the user to another site.
- **Off by default.** The **Check for updates** box in the menu turns it on, with a line saying what is sent: the IP address (seen by GitHub) and the `User-Agent: OpenAutoFilter/<version>`. Nothing else, no identifier, no telemetry.
- **When it runs:** only while the setting is on, on a background thread started when the editor opens, at most once a day (a failed attempt counts), with a 5-second timeout and a 64 KiB limit. Never on the audio thread; `process` never touches it, and the editor reads the answer with `try_lock`. Every failure is silent.
- **The notice:** the menu reads **New version** in orange; inside are **Open release page**, **Skip this version** (remembered) and **Dismiss** (this window only). It never downloads or installs anything.
- **State:** `update.json` in the per-user data folder (`dirs::data_dir()/open-auto-filter`), shared by every instance. Not a parameter or a persisted field, so it isn't saved in sessions or shown in automation.
- **The release:** the release job in `.github/workflows/build.yml` writes `release/latest.json` from the release version, so it's attached with the other downloads.
- **Dependency:** `ureq` 3 (MIT OR Apache-2.0, GPL-compatible) with its default rustls TLS.

## Consequences

- Users who never turn it on make no request and see no change.
- The first release after this one is the first to carry `latest.json`; until then the check falls back to the REST API (60 requests an hour per IP, unauthenticated).
- In the sandboxed AUv3 (ADR 0019) the state file lives in the extension's container, apart from the other formats.
- Not verified: the `releases/latest/download/latest.json` redirect against a real release, and the binary-size cost of `ureq`.
