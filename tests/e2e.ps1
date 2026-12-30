# Full cycle on a real Windows: uninstall -> preview -> clean -> restore.
# Creates and removes its own "Mahix Test App" entries. Run it as administrator on a test machine.
$mahix = Join-Path $PSScriptRoot '..\target\release\mahix.exe'
$uninstall = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$name = 'Mahix Test App'
$program = "$env:ProgramFiles\Mahix Test Co\$name"
$neighbour = "$env:ProgramFiles\Mahix Test Co\Neighbour"
$stranger = "$env:ProgramFiles\Mahix Other Co\$name"
$data = "$env:LOCALAPPDATA\$name"
$target = "$env:ProgramData\Mahix Junction Target"
$junction = "$env:ProgramData\$name"
$user = "HKCU:\Software\$name"
$machine32 = "HKLM:\Software\WOW6432Node\Mahix Test Co\$name"
$all = @((Split-Path $program), (Split-Path $stranger), $data, $junction, $target, $user,
    (Split-Path $machine32), "$uninstall\MahixTest", "$uninstall\MahixNeighbour")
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
    New-Item "$uninstall\MahixTest", "$uninstall\MahixNeighbour" | Out-Null
    Set-ItemProperty "$uninstall\MahixTest" DisplayName "$name 2.1"
    Set-ItemProperty "$uninstall\MahixTest" Publisher 'Mahix Test Co'
    Set-ItemProperty "$uninstall\MahixTest" UninstallString `
        "`"$env:SystemRoot\System32\reg.exe`" delete HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\MahixTest /f"
    Set-ItemProperty "$uninstall\MahixNeighbour" DisplayName 'Neighbour'
    Set-ItemProperty "$uninstall\MahixNeighbour" Publisher 'Mahix Test Co'
    $before = (reg query "HKCU\Software\$name" /s) -join "`n"

    & $mahix list | Select-Object -Last 1
    & $mahix clean $name --yes 2>$null | Out-Null
    Check 'clean refuses while installed' ($LASTEXITCODE -ne 0 -and (Test-Path $data))
    & $mahix uninstall $name --wait 5 | Out-Null
    Check 'uninstall removes the registration' ($LASTEXITCODE -eq 0)
    & $mahix leftovers $name
    & $mahix clean $name | Out-Null
    Check 'preview changes nothing' ((Test-Path $data) -and (Test-Path $user))

    $out = & $mahix clean $name --yes
    Check 'clean succeeds' ($LASTEXITCODE -eq 0)
    $out
    Check 'leftovers are gone' (-not (@($program, $data, $user, $machine32) | Where-Object { Test-Path $_ }))
    Check 'neighbour and unrelated folders stay' ((Test-Path $neighbour) -and (Test-Path $stranger))
    Check 'junction and its target stay' ((Test-Path $junction) -and (Test-Path "$target\keep.txt"))

    & $mahix restore ("$($out[-1])" -split ' ')[-1] | Out-Null
    Check 'restore succeeds' ($LASTEXITCODE -eq 0)
    Check 'files are back' ((Get-Content "$data\cache\settings.txt") -eq 'data' -and (Test-Path $program))
    Check 'registry is identical' (((reg query "HKCU\Software\$name" /s) -join "`n") -eq $before -and (Test-Path $machine32))

    $time = Measure-Command { & $mahix snapshot "$env:TEMP\mahix-test-snapshot.json" | Tee-Object -Variable shot }
    Check "snapshot works: $shot, $([int]$time.TotalSeconds) s" ($LASTEXITCODE -eq 0)
} finally {
    if (Test-Path $junction) { [IO.Directory]::Delete($junction) }
    $all | Where-Object { Test-Path $_ } | Remove-Item -Recurse -Force
    Remove-Item "$env:TEMP\mahix-test-snapshot.json" -ErrorAction SilentlyContinue
}
exit [int]($script:failed -gt 0)
