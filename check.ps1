# fmt, lint, test — the three checks to run before committing.
#
# Nothing in this repo runs them automatically (no CI, no hook), and one rustfmt/clippy
# sweep already drifted unnoticed for a day and a half. Release builds and the one
# hardware session (docs/ADAPTIVE.md, "Acceptance") stay outside this script.
#
#   powershell -NoProfile -File check.ps1

foreach ($step in @(
        { cargo fmt --all -- --check },
        { cargo clippy --all-targets -- -D warnings },
        { cargo test }
    )) {
    & $step
    if ($LASTEXITCODE -ne 0) {
        Write-Host -ForegroundColor Red "failed: $step"
        exit $LASTEXITCODE
    }
}
