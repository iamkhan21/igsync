param([switch]$DebugBuild)
$ErrorActionPreference = 'Stop'
if ($env:IGSYNC_RELEASE_REPO -notmatch '^[\w.-]+/[\w.-]+$' -or !$env:IGSYNC_PUBLIC_KEY -or !$env:TAURI_SIGNING_PRIVATE_KEY) {
    throw 'Missing release repository or signing keys'
}
$version = (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
$tag = "v$version"
if ($env:GITHUB_REF_NAME -and $env:GITHUB_REF_NAME -ne $tag) { throw 'Tag and app version differ' }
$config = @{
    plugins = @{ updater = @{ pubkey = $env:IGSYNC_PUBLIC_KEY.Trim() } }
    bundle = @{ createUpdaterArtifacts = $true }
} | ConvertTo-Json -Depth 5 -Compress
$profile = if ($DebugBuild) { 'debug' } else { 'release' }
$flags = @('build', '--ci', '--config', $config)
if ($DebugBuild) { $flags += '--debug' }
node node_modules/@tauri-apps/cli/tauri.js @flags
if ($LASTEXITCODE) { throw 'Tauri build failed' }
$name = "igsync_${version}_x64-setup.exe"
$bundle = "src-tauri/target/$profile/bundle/nsis"
$file = Join-Path $bundle $name
if (!(Test-Path $file)) { throw 'Missing installer' }
$sig = (Get-Content "$file.sig" -Raw).Trim()
if (!$sig) { throw 'Missing signature' }
@{
    version = $version
    platforms = @{
        'windows-x86_64' = @{
            signature = $sig
            url = "https://github.com/$env:IGSYNC_RELEASE_REPO/releases/download/$tag/$name"
        }
    }
} | ConvertTo-Json -Depth 5 | Set-Content "$bundle/latest.json" -Encoding utf8NoBOM
if (!$DebugBuild -and $env:GITHUB_OUTPUT) { "installer=$file" >> $env:GITHUB_OUTPUT }
