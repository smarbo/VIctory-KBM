# Share the hybrid's saved F1 settings. Import always previews before writing.
param(
    [ValidateSet('Show', 'Export', 'Import', 'Reset')][string]$Action = 'Show',
    [string]$Code,
    [switch]$PreviewOnly
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$file = Join-Path $root 'victory-settings.txt'

function Get-Schema {
    # Keep the share format in step with the F1 menu's actual choices.
    $schema = @{}
    $menu = Join-Path $root 'crates\victory-gpu\src\host\menu.rs'
    foreach ($line in Get-Content -LiteralPath $menu) {
        if ($line -notmatch 'Item \{ var: "(VICTORY_[A-Z0-9_]+)", label: "[^"]+", values: (.+), live: (true|false) \},') { continue }
        $name = $Matches[1]
        $source = $Matches[2]
        if ($source -eq 'ON_UNSET') { $schema[$name] = @('1', ''); continue }
        if ($source -eq 'UNSET_ON') { $schema[$name] = @('', '1'); continue }
        if ($source -eq 'STAGES') { $schema[$name] = @('2', '1', '0'); continue }
        $schema[$name] = @([regex]::Matches($source, '\("([^"]*)",\s*"[^"]*"\)') | ForEach-Object { $_.Groups[1].Value })
    }
    $schema['VICTORY_MFG_UNLOCKER'] = @('', '1')
    $schema['VICTORY_KBM_GTA'] = @('0', '1')
    $schema['VICTORY_MOUSE_WARP'] = @('0', '1')
    $schema['VICTORY_MOUSE_INVERT_Y'] = @('0', '1')
    $schema['VICTORY_MOUSE_SENS'] = @('<number 0.1-20>')
    if ($schema.Count -lt 30) { throw 'Could not read the F1 menu settings schema.' }
    return $schema
}

function Test-Setting([hashtable]$schema, [string]$name, [string]$value) {
    if (-not $schema.ContainsKey($name)) { return $false }
    if ($name -eq 'VICTORY_MOUSE_SENS') {
        $number = 0.0
        return [double]::TryParse($value, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$number) -and
            -not [double]::IsNaN($number) -and $number -ge 0.1 -and $number -le 20.0
    }
    return $schema[$name] -ccontains $value
}

function Read-Settings([string]$content, [hashtable]$schema) {
    $settings = [ordered]@{}
    foreach ($line in ($content -split '\r?\n')) {
        if (-not $line -or $line.StartsWith('#')) { continue }
        if ($line -cnotmatch '^(VICTORY_[A-Z0-9_]+)=(.*)$') { throw "Invalid settings line: $line" }
        $name = $Matches[1]
        $value = $Matches[2]
        if ($settings.Contains($name)) { throw "Duplicate setting: $name" }
        if (-not (Test-Setting $schema $name $value)) { throw "Unsupported value for $name`: $value" }
        $settings[$name] = $value
    }
    return $settings
}

function Format-Settings($settings, [string]$header) {
    $lines = @($header)
    foreach ($name in @($settings.Keys | Sort-Object)) { $lines += "$name=$($settings[$name])" }
    return ($lines -join "`n") + "`n"
}

function Confirm-Preview($before, $after) {
    $changed = 0
    foreach ($name in @(($before.Keys + $after.Keys) | Sort-Object -Unique)) {
        $old = if ($before.Contains($name)) { $before[$name] } else { '<not saved>' }
        $new = if ($after.Contains($name)) { $after[$name] } else { '<remove override>' }
        if ($old -cne $new) {
            Write-Host ("  {0}: {1}  ->  {2}" -f $name, $old, $new)
            $changed++
        }
    }
    if ($changed -eq 0) { Write-Host 'No saved settings would change.'; return $false }
    Write-Host "Changes: $changed"
    return $true
}

$schema = Get-Schema
$current = if (Test-Path -LiteralPath $file) {
    Read-Settings ([IO.File]::ReadAllText($file)) $schema
} else { [ordered]@{} }

switch ($Action) {
    'Show' {
        Write-Host "Saved overrides: $file"
        if ($current.Count -eq 0) { Write-Host '(none; launcher defaults apply)' }
        else { foreach ($name in @($current.Keys | Sort-Object)) { Write-Host "$name=$($current[$name])" } }
    }
    'Export' {
        $text = Format-Settings $current '# VICTORY-HYBRID-1'
        $bytes = [Text.Encoding]::UTF8.GetBytes($text)
        $encoded = [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
        $share = "VHY1:$encoded"
        try {
            Set-Clipboard -Value $share -ErrorAction Stop
            Write-Host 'Share code copied to the clipboard (saved overrides only):'
        } catch {
            Write-Host 'Copy this share code (saved overrides only):'
        }
        Write-Output $share
    }
    'Import' {
        if (-not $Code) { $Code = Read-Host 'Paste a VHY1 share code' }
        if ($Code.Length -gt 24000 -or $Code -cnotmatch '^VHY1:([A-Za-z0-9_-]+)$') { throw 'Invalid VHY1 share code.' }
        $encoded = $Matches[1].Replace('-', '+').Replace('_', '/')
        $encoded += '=' * ((4 - $encoded.Length % 4) % 4)
        $bytes = [Convert]::FromBase64String($encoded)
        if ($bytes.Length -gt 16384) { throw 'Share code is too large.' }
        $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
        if (-not $text.StartsWith("# VICTORY-HYBRID-1`n")) { throw 'Unsupported share-code version.' }
        $incoming = Read-Settings $text $schema
        Write-Host 'Imported saved settings:'
        if ($incoming.Count -eq 0) { Write-Host '  (none; launcher defaults apply)' }
        else { foreach ($name in @($incoming.Keys | Sort-Object)) { Write-Host "  $name=$($incoming[$name])" } }
        Write-Host 'Changes from the current saved file:'
        if (-not (Confirm-Preview $current $incoming)) { break }
        if ($PreviewOnly) { Write-Host 'Preview only; nothing was saved.'; break }
        $answer = Read-Host 'Type APPLY to replace the saved settings, or press Enter to cancel'
        if ($answer -cne 'APPLY') { Write-Host 'Cancelled; nothing was saved.'; break }
        $hadPrevious = Test-Path -LiteralPath $file
        if ($hadPrevious) { Copy-Item -LiteralPath $file -Destination "$file.bak" -Force }
        $saved = Format-Settings $incoming '# Saved by the hybrid settings tool.'
        $temp = Join-Path $root ("victory-settings.tmp." + [guid]::NewGuid().ToString('N'))
        try {
            [IO.File]::WriteAllText($temp, $saved, [Text.UTF8Encoding]::new($false))
            Move-Item -LiteralPath $temp -Destination $file -Force
        } finally { Remove-Item -LiteralPath $temp -ErrorAction SilentlyContinue }
        Write-Host "Saved to $file. Changes apply on the next launch."
        if ($hadPrevious) { Write-Host "Previous settings backed up to $file.bak" }
    }
    'Reset' {
        Write-Host 'Preview: remove all saved overrides; launcher defaults will apply.'
        if ($current.Count -eq 0) { Write-Host 'There are no saved overrides.'; break }
        if ($PreviewOnly) { Write-Host 'Preview only; nothing was saved.'; break }
        $answer = Read-Host 'Type RESET to remove the saved settings, or press Enter to cancel'
        if ($answer -cne 'RESET') { Write-Host 'Cancelled; nothing was saved.'; break }
        Copy-Item -LiteralPath $file -Destination "$file.bak" -Force
        Remove-Item -LiteralPath $file
        Write-Host "Saved overrides removed. Backup: $file.bak"
    }
}
