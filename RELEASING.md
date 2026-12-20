# Publishing Windows updates

## Set up once

1. After `npm ci`, run `npx tauri signer generate -w "$HOME/.tauri/igsync.key"`
   in PowerShell. Create the `.tauri` directory first if needed. Choose a
   strong password and keep an offline backup of the key and password.
   Existing installations trust this key for future updates.
2. Create a GitHub Actions environment named **release**. Restrict deployments
   to trusted version tags and require review before granting access to secrets.
3. Add the contents of `igsync.key.pub` as the environment variable
   `IGSYNC_PUBLIC_KEY`. Add the contents of `igsync.key` as the secret
   `TAURI_SIGNING_PRIVATE_KEY` and its password as the secret
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Use the file contents, never paths.

## Publish a version

1. Set the same version in package.json, src-tauri/Cargo.toml and
   src-tauri/tauri.conf.json. Refresh both lockfiles and commit the changes.
2. Push a matching tag such as `v0.1.0`. The release workflow tests the app,
   builds an x64 installer, signs the update and creates a draft release.
3. Review the notes and test the installer. Confirm the installer, its
   `.sig` and `latest.json` are attached. Publish as the latest stable release.
4. Check an older signed installation against the new release. Verify that
   **Later** keeps it running and **Install update** opens the installer.

The first installation requires the release installer. Builds from
`npm run build` have no configured update channel. Tauri update signatures
are separate from Windows Authenticode publisher certificates.

See the [Tauri updater guide](https://v2.tauri.app/plugin/updater/).
