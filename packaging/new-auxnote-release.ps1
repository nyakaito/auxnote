param(
    [Parameter(Mandatory)] [string] $Executable,
    [Parameter(Mandatory)] [string] $OutputDirectory
)

$ErrorActionPreference = 'Stop'
$executablePath = (Resolve-Path -LiteralPath $Executable).Path
$versionOutput = & $executablePath --version
$versionMatch = [regex]::Match(($versionOutput -join [char]10).Trim(), '^auxnote (\d+\.\d+\.\d+)$')
if ($LASTEXITCODE -ne 0 -or !$versionMatch.Success) {
    throw 'Expected an Auxnote Windows executable reporting a stable version.'
}
$version = $versionMatch.Groups[1].Value
$stem = "auxnote-v$version-x86_64-pc-windows-msvc"
$output = [IO.Path]::GetFullPath($OutputDirectory)
$bundle = Join-Path $output $stem
$archive = "$bundle.zip"
$checksums = Join-Path $output 'checksums.txt'
foreach ($file in @($bundle, $archive, $checksums, "$checksums.sig")) {
    if (Test-Path -LiteralPath $file) {
        throw "Release output exists: $file. Use an empty output directory."
    }
}
$null = New-Item -ItemType Directory -Path $bundle
Copy-Item -LiteralPath $executablePath -Destination (Join-Path $bundle 'Auxnote.exe')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'auxnote-portable.txt') -Destination $bundle
$repo = Split-Path -Parent $PSScriptRoot
Copy-Item -LiteralPath (Join-Path $repo 'AUXNOTE.md'),(Join-Path $repo 'LICENSE') -Destination $bundle
$notices = Join-Path $bundle 'third-party-notices'
$null = New-Item -ItemType Directory -Path $notices
Copy-Item -LiteralPath (Join-Path $repo 'assets/fonts/Inter-LICENSE.txt'),(Join-Path $repo 'assets/fonts/NotoEmoji-LICENSE.txt') -Destination $notices
Copy-Item -LiteralPath (Join-Path $repo 'assets/icons/LICENSE.txt') -Destination (Join-Path $notices 'icons-LICENSE.txt')
Compress-Archive -LiteralPath $bundle -DestinationPath $archive -CompressionLevel Optimal
$sha = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText($checksums, "$sha  $stem.zip" + [char]10, [Text.UTF8Encoding]::new($false))
Write-Output "Prepared $archive. Sign checksums.txt before publishing."
