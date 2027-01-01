# Optional interactive setup. No mail, tokens or profile data are read.
$ErrorActionPreference = 'Stop'
$Model = 'qwen2.5:1.5b'
$Ollama = Join-Path $env:LOCALAPPDATA 'Programs\Ollama\ollama.exe'
$WinGet = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\winget.exe'
$Endpoint = 'http://127.0.0.1:11434'
function Test-LocalOllama {
    $listeners = @(Get-NetTCPConnection -State Listen -LocalPort 11434 -ErrorAction SilentlyContinue)
    if ($listeners.Count -eq 0) { return $false }
    foreach ($listener in $listeners) {
        if ($listener.LocalAddress -notin @('127.0.0.1','::1')) {
            throw 'Ollama is reachable from the network. Restrict it to loopback before continuing.'
        }
        $owner = Get-Process -Id $listener.OwningProcess
        if ($owner.Path -ne $Ollama) { throw 'An unexpected program owns the model port.' }
    }
    return $true
}
try {
    Write-Host 'Optional Ollama setup downloads the engine and Qwen 2.5 1.5B (about 1 GB for the model).'
    Write-Host 'Review the package terms in WinGet. No external AI provider will be enabled.'
    if ($env:OLLAMA_HOST -and $env:OLLAMA_HOST -notin @($Endpoint,'127.0.0.1:11434')) {
        throw 'A custom Ollama endpoint is configured. Existing settings were left unchanged.'
    }
    $env:OLLAMA_HOST = $Endpoint
    $env:OLLAMA_NO_CLOUD = '1'
    $running = Test-LocalOllama
    if (!(Test-Path -LiteralPath $Ollama -PathType Leaf)) {
        if (!(Test-Path -LiteralPath $WinGet)) { throw 'Windows Package Manager is required.' }
        & $WinGet install --id Ollama.Ollama --exact --source winget --scope user
        if ($LASTEXITCODE -ne 0) { throw "WinGet did not finish installation ($LASTEXITCODE)." }
    }
    if (!(Test-Path -LiteralPath $Ollama -PathType Leaf)) { throw 'Ollama was not found in the expected per-user directory.' }
    if (!$running -and !(Test-LocalOllama)) {
        Start-Process -FilePath $Ollama -ArgumentList 'serve' -WindowStyle Hidden
    }
    for ($i = 0; $i -lt 30 -and !(Test-LocalOllama); $i++) { Start-Sleep -Seconds 1 }
    if (!(Test-LocalOllama)) { throw 'The local Ollama endpoint did not start.' }
    & $Ollama pull $Model
    if ($LASTEXITCODE -ne 0) { throw 'The model download failed.' }
    if (!(Test-LocalOllama)) { throw 'The local Ollama endpoint stopped.' }
    $models = Invoke-RestMethod -Uri "$Endpoint/api/tags" -MaximumRedirection 0 -TimeoutSec 15
    $match = @($models.models | Where-Object { $_.name -eq $Model })
    if ($match.Count -ne 1 -or $match[0].digest -notmatch '^(sha256:)?65ec06548149[0-9a-f]{52}$') {
        throw 'Model ID differs from the reviewed version. Verify it before use.'
    }
    Write-Host "Ready. In Lookout Mail select Settings > AI > Local and choose $Model."
    Write-Host 'Verify offline operation before using private mail. Existing server settings were not changed.'
} catch {
    Write-Warning $_.Exception.Message
    Write-Warning 'Local AI setup is incomplete. Lookout Mail can still be used without AI.'
    Read-Host 'Press Enter to close'
    exit 1
}
Read-Host 'Press Enter to close'
