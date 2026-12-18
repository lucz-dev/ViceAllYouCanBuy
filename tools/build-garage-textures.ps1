param(
    [Parameter(Mandatory)][string]$SourceDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
# Pixel coordinates of the garage entrances in the original 640 x 360 captures.
$centres = @{
    '54b80379'=319; '6b73f22b'=320; 'ba1ca319'=321; '3a65e599'=333
    '72254fb4'=341; 'pt-diablo-roofing'=318; 'bb1c2bf6'=191; 'a5e222d4'=321
    '03a8c82a'=320; '6a1e2fa5'=311; '82398b06'=347; '5f5294a6'=323
}
$src = (Resolve-Path -LiteralPath $SourceDirectory).Path
$dst = [IO.Directory]::CreateDirectory($OutputDirectory).FullName
if ($src -eq $dst) { throw 'Keep original captures separate from the packed textures.' }
$manifest = Import-Csv -LiteralPath (Join-Path $src 'origins.csv')
if ($manifest.Count -ne $centres.Count) { throw 'Incomplete source set.' }
foreach ($row in $manifest) {
    $stem = [IO.Path]::GetFileNameWithoutExtension($row.File)
    if (!$centres.ContainsKey($stem) -or $row.File -ne "$stem.png") { throw $row.File }
    $from = Join-Path $src $row.File
    $to = Join-Path $dst $row.File
    if ((Get-FileHash -LiteralPath $from).Hash -ne $row.SHA256) { throw "Original mismatch $stem" }
    $bitmap = [Drawing.Bitmap]::new($from)
    try {
        if ($bitmap.Width -ne 640 -or $bitmap.Height -ne 360) { throw "Unexpected source size $stem" }
        $left = $centres[$stem] - 180
        $rect = [Drawing.Rectangle]::new($left,0,360,360)
        $texture = $bitmap.Clone($rect,$bitmap.PixelFormat)
        try { $texture.Save($to,[Drawing.Imaging.ImageFormat]::Png) }
        finally { $texture.Dispose() }
    } finally { $bitmap.Dispose() }
    $row | Add-Member -NotePropertyName CropLeft -NotePropertyValue $left
    $row | Add-Member -NotePropertyName SquareSHA256 -NotePropertyValue ((Get-FileHash -LiteralPath $to).Hash.ToLowerInvariant())
}
$manifest | Export-Csv -LiteralPath (Join-Path $dst 'origins.csv') -NoTypeInformation -Encoding utf8
