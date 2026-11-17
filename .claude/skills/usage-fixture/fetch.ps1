$ErrorActionPreference = 'Stop'
$o = (Get-Content "$env:USERPROFILE\.claude\.credentials.json" -Raw | ConvertFrom-Json).claudeAiOauth
if ([DateTimeOffset]::FromUnixTimeMilliseconds($o.expiresAt) -lt [DateTimeOffset]::UtcNow) {
    Write-Output 'Login expired: open Claude Code once, then retry.'; exit 1
}
$r = Invoke-WebRequest -UseBasicParsing -Uri 'https://api.anthropic.com/api/oauth/usage' -Headers @{
    Authorization    = "Bearer $($o.accessToken)"
    'anthropic-beta' = 'oauth-2025-04-20'
}
if ($r.Content.Contains($o.accessToken)) { Write-Output 'Response contains the token; not saving.'; exit 1 }
New-Item -ItemType Directory -Force 'tests\fixtures' | Out-Null
[IO.File]::WriteAllText((Join-Path (Get-Location) 'tests\fixtures\usage.json'), $r.Content)
Write-Output "Saved tests\fixtures\usage.json (HTTP $($r.StatusCode))"
