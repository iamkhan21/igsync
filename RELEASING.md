# Publishing Windows updates

Every push to `main` that changes the app queues one Windows release, including
merges. Pushes that only touch documentation don't. A push with multiple commits
produces one release. Pull requests run the same tests, plus lints, through
`check.yml`, without access to the signing key.
The workflow publishes automatically after tests, packaging and signing succeed.
Other branches and tag pushes do not trigger releases.

## Set up once

1. After `npm ci`, run `npx tauri signer generate -w "$HOME/.tauri/igsync.key"`
   in PowerShell. Create the `.tauri` directory first if needed. Choose a
   strong password and keep an offline backup of the key and password.
   Existing installations trust this key for future updates.
2. In GitHub Settings, restrict the **release** environment to the **main**
   branch. Remove any tag-only rule or manual approval requirement left from
   the previous workflow. Protect main so only trusted changes can run with
   signing credentials. Allow Actions to create release tags and releases.
3. Add the contents of `igsync.key.pub` as the environment variable
   `IGSYNC_PUBLIC_KEY`. Add the contents of `igsync.key` as the secret
   `TAURI_SIGNING_PRIVATE_KEY` and its password as the secret
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Use the file contents, never paths.

## Versions and notes

The major and minor come from `src-tauri/tauri.conf.json`. The patch is the
GitHub Actions workflow run number. Run 17 produces `v0.1.17`, tagged at
the exact pushed commit. Failed runs can leave gaps. Retries reuse the same
number and refuse to overwrite existing tags. Keep the workflow filename
stable to preserve the counter.

[git-cliff](https://git-cliff.org/) groups commit subjects since the last
release into the GitHub release notes. Plain English works, for example
`Add workout previews` or `Fix login timeout`. The full history is attached
as `CHANGELOG.md` alongside the installer, its signature and `latest.json`.
All version overrides and generated files stay on the runner, so no bot
commits are needed.

The first installation requires the release installer. Builds from
`npm run build` have no configured update channel. Tauri update signatures
are separate from Windows Authenticode publisher certificates.

Workflow actions are pinned to commit hashes because this job holds the signing
key. To update one, replace the hash and the version comment beside it.

See the [Tauri updater guide](https://v2.tauri.app/plugin/updater/).
