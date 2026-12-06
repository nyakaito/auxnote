param(
    [Parameter(Mandatory)]
    [string] $Executable,
    [Parameter(Mandatory)]
    [string] $OutputDirectory,
    [string] $StripTool,
    [ValidatePattern('^Auxnote-[A-Za-z0-9-]+$')]
    [string] $BundleName = 'Auxnote-Player-Windows-x64-preview'
)

$ErrorActionPreference = 'Stop'
$executablePath = (Resolve-Path -LiteralPath $Executable).Path
$playerRoot = Split-Path -Parent $PSScriptRoot
$output = [IO.Path]::GetFullPath($OutputDirectory)
$bundle = Join-Path $output $BundleName
$archive = "$bundle.zip"

if ((Test-Path -LiteralPath $bundle) -or (Test-Path -LiteralPath $archive)) {
    throw "Preview output already exists. Choose a new output directory."
}

$null = New-Item -ItemType Directory -Path $bundle
$player = Join-Path $bundle 'Auxnote.exe'
Copy-Item -LiteralPath $executablePath -Destination $player
if ($StripTool) {
    & $StripTool --strip-debug $player
    if ($LASTEXITCODE -ne 0) { throw "Could not strip Windows debug symbols" }
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'auxnote-portable.txt') -Destination $bundle
Copy-Item -LiteralPath (Join-Path $playerRoot 'AUXNOTE.md') -Destination $bundle
Copy-Item -LiteralPath (Join-Path $playerRoot 'LICENSE') -Destination $bundle
$assets = New-Item -ItemType Directory -Path (Join-Path $bundle 'assets/auxnote')
Copy-Item -LiteralPath (Join-Path $playerRoot 'assets/auxnote/icon-dark-256.png') -Destination $assets.FullName

Compress-Archive -LiteralPath $bundle -DestinationPath $archive -CompressionLevel Optimal
Get-Item -LiteralPath $archive
