# Full cycle on a real Windows: uninstall -> preview -> clean -> restore.
# Creates and removes its own "Zalix Test App" entries. Run it as administrator on a test machine.
$zalix = Join-Path $PSScriptRoot '..\target\release\zalix.exe'
$uninstall = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$name = 'Zalix Test App'
$program = "$env:ProgramFiles\Zalix Test Co\$name"
$neighbour = "$env:ProgramFiles\Zalix Test Co\Neighbour"
$stranger = "$env:ProgramFiles\Zalix Other Co\$name"
$data = "$env:LOCALAPPDATA\$name"
$target = "$env:ProgramData\Zalix Junction Target"
$junction = "$env:ProgramData\$name"
$user = "HKCU:\Software\$name"
$machine32 = "HKLM:\Software\WOW6432Node\Zalix Test Co\$name"
$all = @((Split-Path $program), (Split-Path $stranger), $data, $junction, $target, $user,
    (Split-Path $machine32), "$uninstall\ZalixTest", "$uninstall\ZalixNeighbour")
if ($all | Where-Object { Test-Path $_ }) { throw 'Items of an earlier run exist; remove them first.' }

$script:failed = 0
function Check($text, $ok) {
    if ($ok) { "ok    $text" } else { "FAIL  $text"; $script:failed++ }
}
try {
    New-Item -ItemType Directory $program, $neighbour, $stranger, "$data\cache", $target | Out-Null
    Set-Content "$data\cache\settings.txt" 'data'
    Set-Content "$target\keep.txt" 'keep'
    New-Item -ItemType Junction $junction -Target $target | Out-Null
    New-Item "$user\Sub", $machine32 -Force | Out-Null
    New-ItemProperty $user Bin -PropertyType Binary -Value ([byte[]](1, 2, 255)) | Out-Null
    New-ItemProperty $user Path -PropertyType ExpandString -Value '%TEMP%\x' | Out-Null
    New-ItemProperty $user Many -PropertyType MultiString -Value 'a', 'b' | Out-Null
    New-ItemProperty $machine32 View -Value '32' | Out-Null
    New-Item "$uninstall\ZalixTest", "$uninstall\ZalixNeighbour" | Out-Null
    Set-ItemProperty "$uninstall\ZalixTest" DisplayName "$name 2.1"
    Set-ItemProperty "$uninstall\ZalixTest" Publisher 'Zalix Test Co'
    Set-ItemProperty "$uninstall\ZalixTest" UninstallString `
        "`"$env:SystemRoot\System32\reg.exe`" delete HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\ZalixTest /f"
    Set-ItemProperty "$uninstall\ZalixNeighbour" DisplayName 'Neighbour'
    Set-ItemProperty "$uninstall\ZalixNeighbour" Publisher 'Zalix Test Co'
    $before = (reg query "HKCU\Software\$name" /s) -join "`n"

    & $zalix list | Select-Object -Last 1
    & $zalix clean $name --yes 2>$null | Out-Null
    Check 'clean refuses while installed' ($LASTEXITCODE -ne 0 -and (Test-Path $data))
    & $zalix uninstall $name --wait 5 | Out-Null
    Check 'uninstall removes the registration' ($LASTEXITCODE -eq 0)
    & $zalix leftovers $name
    & $zalix clean $name | Out-Null
    Check 'preview changes nothing' ((Test-Path $data) -and (Test-Path $user))

    $out = & $zalix clean $name --yes
    Check 'clean succeeds' ($LASTEXITCODE -eq 0)
    $out
    Check 'leftovers are gone' (-not (@($program, $data, $user, $machine32) | Where-Object { Test-Path $_ }))
    Check 'neighbour and unrelated folders stay' ((Test-Path $neighbour) -and (Test-Path $stranger))
    Check 'junction and its target stay' ((Test-Path $junction) -and (Test-Path "$target\keep.txt"))

    & $zalix restore ("$($out[-1])" -split ' ')[-1] | Out-Null
    Check 'restore succeeds' ($LASTEXITCODE -eq 0)
    Check 'files are back' ((Get-Content "$data\cache\settings.txt") -eq 'data' -and (Test-Path $program))
    Check 'registry is identical' (((reg query "HKCU\Software\$name" /s) -join "`n") -eq $before -and (Test-Path $machine32))

    $time = Measure-Command { & $zalix snapshot "$env:TEMP\zalix-test-snapshot.json" | Tee-Object -Variable shot }
    Check "snapshot works: $shot, $([int]$time.TotalSeconds) s" ($LASTEXITCODE -eq 0)
} finally {
    if (Test-Path $junction) { [IO.Directory]::Delete($junction) }
    $all | Where-Object { Test-Path $_ } | Remove-Item -Recurse -Force
    Remove-Item "$env:TEMP\zalix-test-snapshot.json" -ErrorAction SilentlyContinue
}
exit [int]($script:failed -gt 0)
