# Read the x64 PE import directory without depending on Visual Studio's developer shell.
param([string] $Executable = "$PSScriptRoot\..\dist\WriteWatch\WriteWatch.exe")
$ErrorActionPreference = 'Stop'
$bytes = [IO.File]::ReadAllBytes((Resolve-Path $Executable).Path)
function Read-UInt32([int] $Offset) {
    [BitConverter]::ToUInt32($bytes, $Offset)
}
function Read-UInt16([int] $Offset) {
    [BitConverter]::ToUInt16($bytes, $Offset)
}
$pe = Read-UInt32 60
$header = $pe + 24
if ((Read-UInt32 $pe) -ne 0x4550 -or (Read-UInt16 $header) -ne 0x20b) {
    throw "Expected a 64-bit PE executable"
}
$count = Read-UInt16 ($pe + 6)
$table = $header + (Read-UInt16 ($pe + 20))
function Resolve-ImageOffset([uint32] $Rva) {
    for ($index = 0; $index -lt $count; $index++) {
        $entry = $table + 40 * $index
        $base = Read-UInt32 ($entry + 12)
        $length = Read-UInt32 ($entry + 16)
        if ($Rva -ge $base -and $Rva -lt $base + $length) {
            return (Read-UInt32 ($entry + 20)) + $Rva - $base
        }
    }
    throw "Invalid image address $Rva"
}
$descriptor = Resolve-ImageOffset (Read-UInt32 ($header + 120))
$imports = while ($name = Read-UInt32 ($descriptor + 12)) {
    $start = Resolve-ImageOffset $name
    $end = [Array]::IndexOf($bytes, [byte] 0, [int] $start)
    [Text.Encoding]::ASCII.GetString($bytes, $start, $end - $start)
    $descriptor += 20
}
$imports | Sort-Object -Unique
if ($imports -match '^(VCRUNTIME|MSVCP[0-9]|sqlite3)') {
    throw "Unexpected external runtime dependency"
}
