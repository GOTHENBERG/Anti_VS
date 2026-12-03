[CmdletBinding()]
param(
    [string]$Remote = 'origin',
    [string]$Branch,
    [string]$CommitMessage = 'train: update AI models checkpoint'
)

$ErrorActionPreference = 'Stop'
$gitExit = 1

try {
    $repo = Split-Path -Parent $PSScriptRoot
    Push-Location -LiteralPath $repo
    try {
        $branchRef = & git symbolic-ref --quiet HEAD
        if ($LASTEXITCODE -ne 0) {
            $gitExit = $LASTEXITCODE
            throw 'Git could not resolve the current branch. Switch to an attached branch before publishing models.'
        }
        if (!$branchRef.StartsWith('refs/heads/')) { throw "HEAD does not point to a branch: $branchRef" }
        $currentBranch = $branchRef.Substring('refs/heads/'.Length)
        if (!$Branch) { $Branch = $currentBranch }
        if ($Branch -cne $currentBranch) {
            throw "Current branch is '$currentBranch'. Switch to '$Branch' before publishing to it."
        }
        if ($Remote.StartsWith('-')) { throw 'Pass a configured Git remote name.' }
        & git remote get-url --push -- $Remote | Out-Null
        if ($LASTEXITCODE -ne 0) {
            $gitExit = $LASTEXITCODE
            throw "Git could not resolve push remote '$Remote'."
        }

        & git add -A -- models/
        if ($LASTEXITCODE -ne 0) {
            $gitExit = $LASTEXITCODE
            throw "git add models/ exited with code $gitExit"
        }
        & git diff --cached --quiet -- models/
        if ($LASTEXITCODE -eq 1) {
            & git commit --only -m $CommitMessage -- models/
            if ($LASTEXITCODE -ne 0) {
                $gitExit = $LASTEXITCODE
                throw "git commit models/ exited with code $gitExit"
            }
        } elseif ($LASTEXITCODE -ne 0) {
            $gitExit = $LASTEXITCODE
            throw "git diff --cached models/ exited with code $gitExit"
        } else {
            Write-Output 'No model changes to commit. Pushing the existing branch tip.'
        }

        & git push -- $Remote "HEAD:refs/heads/$Branch"
        if ($LASTEXITCODE -ne 0) {
            $gitExit = $LASTEXITCODE
            throw "git push to '$Remote/$Branch' exited with code $gitExit"
        }
        Write-Output "Published branch '$Branch' to '$Remote'."
    } finally {
        Pop-Location
    }
    exit 0
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit $gitExit
}
