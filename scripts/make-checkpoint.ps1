# Builds a checkpoint APK for the owner's tablet: release build (optimised, not debuggable),
# signed with the debug key, arm64 (the tablet's ABI) only. Writes dist/pesto-<Name>.apk and
# prints its SHA-256. With -Publish, also creates the GitHub pre-release <Name> on the current
# branch (koffee-dev/pesto) with the APK attached and -NotesFile as its description.
param(
    [Parameter(Mandatory = $true)][string]$Name,
    [switch]$Publish,
    [string]$NotesFile,
    # Bundle the owner's own brushes (scripts/pack-my-brushes.ps1). Private builds only.
    [switch]$PersonalBrushes
)
if ($PersonalBrushes -and $Publish) { throw "builds with personal brushes are private: they must not be published" }
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\.."
$env:JAVA_HOME = if ($env:PESTO_JAVA_HOME) { $env:PESTO_JAVA_HOME } else { "$env:USERPROFILE\.jdks\jdk-21.0.13.1+2" }

Push-Location "$root\app"
try {
    # Gradle and cargo-ndk log to stderr; in Windows PowerShell that must not count as failure.
    $ErrorActionPreference = 'Continue'
    # As an environment variable: gradlew.bat (cmd) would split "-Pname=value" at the "=".
    $env:ORG_GRADLE_PROJECT_pestoPersonalBrushes = if ($PersonalBrushes) { "true" } else { "false" }
    & .\gradlew.bat :androidApp:assembleRelease 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { throw "Gradle build failed ($code)" }
} finally { Pop-Location }

$apk = Get-ChildItem "$root\app\androidApp\build\outputs\apk\release" -Filter *.apk | Select-Object -First 1
if (-not $apk) { throw "no release APK produced" }
New-Item -ItemType Directory -Force "$root\dist" | Out-Null
$out = Join-Path "$root\dist" "pesto-$Name.apk"
Copy-Item $apk.FullName $out -Force
$hash = (Get-FileHash $out -Algorithm SHA256).Hash.ToLower()
"$out"
"sha256 $hash"
"size $([math]::Round((Get-Item $out).Length / 1MB, 1)) MB"

if ($Publish) {
    if (-not $NotesFile) { throw "-Publish needs -NotesFile" }
    $branch = (git -C $root rev-parse --abbrev-ref HEAD).Trim()
    $ErrorActionPreference = 'Continue'  # git reports progress on stderr
    git -C $root push origin $branch 2>&1 | ForEach-Object { "$_" }
    $pushed = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($pushed -ne 0) { throw "git push failed" }
    gh release create $Name $out --repo koffee-dev/pesto --target $branch --prerelease --title $Name --notes-file $NotesFile
    if ($LASTEXITCODE -ne 0) { throw "gh release create failed" }
}
