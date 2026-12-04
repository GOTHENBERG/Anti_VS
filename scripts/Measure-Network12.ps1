param([string]$OutputDirectory = "scratch/audit-12-sol")
$ErrorActionPreference = "Stop"
$out = New-Item -Force -ItemType Directory $OutputDirectory
function Checked($program, $arguments, $log) {
    & $program @arguments *> $log
    if ($LASTEXITCODE -ne 0) {
        Get-Content $log -Tail 15
        throw "$program failed, see $log"
    }
}
$flags = @("--locked","--release","--features","audit12")
$oldMode = $env:ANTI_VS_AUDIT12_MODE
try {
    $sourceFiles = @((git ls-files -m -o --exclude-standard -- src) | Sort-Object -Unique)
    $sourceFiles += "Cargo.toml","Cargo.lock","rust-toolchain.toml","scripts/analyze_network12.py","scripts/Measure-Network12.ps1"
    $hashes = [ordered]@{}
    foreach ($file in $sourceFiles) {
        $hashes[$file] = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    [ordered]@{base_commit = (git rev-parse HEAD); rustc = (rustc --version); source_sha256 = $hashes} |
        ConvertTo-Json -Depth 4 | Set-Content -Encoding utf8 "$out/build-identity.json"
    Checked cargo (@("build") + $flags) "$out/build.log"
    Checked cargo (@("test") + $flags + "--no-run") "$out/compile.log"
    foreach ($rep in 1..3) {
        $modes = if ($rep -eq 2) { "delta","full" } else { "full","delta" }
        foreach ($mode in $modes) {
            $env:ANTI_VS_AUDIT12_MODE = $mode
            Checked cargo (@("test") + $flags + @("sol12_matrix","--","--ignored","--nocapture","--test-threads=1")) "$out/matrix-$mode-$rep.log"
            Checked "target/release/Anti_VS.exe" @("--audit-network-live","$out/live-$mode-$rep.jsonl","--audit12-dense") "$out/live-$mode-$rep.log"
        }
    }
    $env:ANTI_VS_AUDIT12_MODE = "delta"
    Checked cargo (@("test") + $flags + @("sol12_lan_key_loss","--","--ignored")) "$out/key-loss.log"
    Checked cargo (@("test") + $flags + @("sol12_direct_delta_reconnect","--","--ignored")) "$out/direct.log"
    Checked cargo (@("test") + $flags + @("sol12_captures","--","--ignored","--nocapture")) "$out/captures.log"
    Checked python @("scripts/analyze_network12.py",$out.FullName) "$out/analysis.log"
} finally {
    $env:ANTI_VS_AUDIT12_MODE = $oldMode
}
