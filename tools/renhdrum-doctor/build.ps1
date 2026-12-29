param(
    [switch]$BuildDll
)
$ErrorActionPreference = 'Stop'

$Dir      = $PSScriptRoot
$RepoRoot = (Resolve-Path (Join-Path $Dir '..\..')).Path
$OutDir   = Join-Path $Dir 'out'
$DllSrc   = Join-Path $RepoRoot 'target\release\renhdrum.dll'

if ($BuildDll -or -not (Test-Path $DllSrc)) {
    Push-Location $RepoRoot
    try {
        & cargo build --release --locked
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }
    } finally { Pop-Location }
}

$EnvExe  = 'C:\msys64\usr\bin\env.exe'
$UcrtBin = 'C:\msys64\ucrt64\bin'
$SdlDll  = Join-Path $UcrtBin 'SDL3.dll'
if (-not (Test-Path $EnvExe)) { throw "MSYS2 env.exe not found at $EnvExe" }
if (-not (Test-Path $SdlDll)) { throw "SDL3.dll not found at $SdlDll" }

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$Exe = Join-Path $OutDir 'renhdrum-doctor.exe'

Write-Host 'Compiling renhdrum-doctor.exe (UCRT64 gcc -O2 -Wall)...'
& $EnvExe 'PATH=/ucrt64/bin:/c/Windows/System32' /ucrt64/bin/gcc.exe -O2 -Wall `
    "-I$(Join-Path $RepoRoot 'include')" `
    (Join-Path $Dir 'renhdrum_doctor.c') `
    -lSDL3 -o $Exe
if ($LASTEXITCODE -ne 0) { throw "gcc failed (exit $LASTEXITCODE)" }

Copy-Item -Force $DllSrc (Join-Path $OutDir 'renhdrum.dll')
Copy-Item -Force $SdlDll (Join-Path $OutDir 'SDL3.dll')

# Copy any transitive UCRT64 runtime DLLs required by renhdrum-doctor.exe or SDL3.dll
$ObjdumpBin = Join-Path $UcrtBin 'objdump.exe'
$Visited = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
$Queue   = New-Object 'System.Collections.Generic.Queue[string]'
$Queue.Enqueue($Exe)
$Queue.Enqueue((Join-Path $OutDir 'SDL3.dll'))

while ($Queue.Count -gt 0) {
    $Bin = $Queue.Dequeue()
    $Lines = & $EnvExe 'PATH=/ucrt64/bin:/c/Windows/System32' $ObjdumpBin -p $Bin 2>$null
    if ($LASTEXITCODE -ne 0) { continue }
    foreach ($Line in $Lines) {
        if ($Line -match 'DLL Name:\s+(\S+)') {
            $DllName = $Matches[1]
            if ($Visited.Add($DllName)) {
                $Candidate = Join-Path $UcrtBin $DllName
                if (Test-Path $Candidate) {
                    $Dest = Join-Path $OutDir $DllName
                    Copy-Item -Force $Candidate $Dest
                    $Queue.Enqueue($Dest)
                }
            }
        }
    }
}

Write-Host "Built renhdrum-doctor in $OutDir"
Get-ChildItem $OutDir | Select-Object Name, Length | Format-Table -AutoSize
