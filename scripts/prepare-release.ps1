param([Parameter(Mandatory)][ValidateRange(1, 65535)][int]$RunNumber)
$ErrorActionPreference = 'Stop'

# The run number is stable across retries. Keep version changes in the runner.
$base = [version](Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
$version = "$($base.Major).$($base.Minor).$RunNumber"
$tag = "v$version"
$tags = @(git tag --list | Where-Object { $_ -match '^v[0-9]+\.[0-9]+\.[0-9]+$' })
if ($LASTEXITCODE) { throw 'Could not read release tags' }
if ($tags -contains $tag) { throw "$tag already exists. Refusing to replace a release." }
$newer = @($tags | Where-Object { [version]$_.Substring(1) -gt [version]$version })

$cliff = './node_modules/.bin/git-cliff.cmd'
& $cliff --tag $tag --unreleased --strip header --output RELEASE_NOTES.md
if ($LASTEXITCODE) { throw 'Could not generate release notes' }
& $cliff --tag $tag --output CHANGELOG.md
if ($LASTEXITCODE) { throw 'Could not generate changelog' }
Write-Host "Preparing $tag"
if ($env:GITHUB_OUTPUT) {
    "version=$version" >> $env:GITHUB_OUTPUT
    "tag=$tag" >> $env:GITHUB_OUTPUT
    "latest=$($newer.Count -eq 0)" >> $env:GITHUB_OUTPUT
}
