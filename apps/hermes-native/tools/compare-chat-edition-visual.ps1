[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Reference,
    [Parameter(Mandatory)][string]$Candidate,
    [Parameter(Mandatory)][string]$OutputPrefix
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$referencePath = (Resolve-Path -LiteralPath $Reference).Path
$candidatePath = (Resolve-Path -LiteralPath $Candidate).Path
$prefix = [IO.Path]::GetFullPath($OutputPrefix)
$parent = Split-Path -Parent $prefix
if (!(Test-Path -LiteralPath $parent -PathType Container)) { throw 'Output directory must exist.' }
$jsonPath = "$prefix.json"
$diffPath = "$prefix.png"
if ((Test-Path -LiteralPath $jsonPath) -or (Test-Path -LiteralPath $diffPath)) {
    throw 'Refusing to replace existing comparison evidence.'
}
$referenceImage = [Drawing.Bitmap]::new($referencePath)
$candidateImage = [Drawing.Bitmap]::new($candidatePath)
$diffImage = $null
$jsonTemp = $null
$pngTemp = $null
try {
    $width = $referenceImage.Width
    $height = $referenceImage.Height
    if ($width -ne $candidateImage.Width -or $height -ne $candidateImage.Height) {
        throw 'Reference and candidate dimensions must match.'
    }
    # Regions follow the supplied 1672x941 mockup. Scale coordinates for other sizes.
    $regions = @(
        @{ name='all'; box=@(0,0,1672,941) },
        @{ name='header'; box=@(0,0,1672,113) },
        @{ name='activity_rail'; box=@(0,113,95,941) },
        @{ name='transcript'; box=@(95,113,1312,832) },
        @{ name='task_manager'; box=@(1312,113,1672,941) },
        @{ name='composer'; box=@(95,832,1312,904) },
        @{ name='footer'; box=@(95,904,1312,941) }
    )
    $diffImage = [Drawing.Bitmap]::new($width, $height)
    $measurements = @()
    foreach ($region in $regions) {
        $box = $region.box
        $left = [Math]::Floor($box[0] * $width / 1672)
        $top = [Math]::Floor($box[1] * $height / 941)
        $right = [Math]::Floor($box[2] * $width / 1672)
        $bottom = [Math]::Floor($box[3] * $height / 941)
        [long]$sum = 0
        [long]$above16 = 0
        [long]$above48 = 0
        [long]$count = 0
        for ($y = $top; $y -lt $bottom; $y++) {
            for ($x = $left; $x -lt $right; $x++) {
                $a = $referenceImage.GetPixel($x, $y)
                $b = $candidateImage.GetPixel($x, $y)
                $dr = [Math]::Abs([int]$a.R - [int]$b.R)
                $dg = [Math]::Abs([int]$a.G - [int]$b.G)
                $db = [Math]::Abs([int]$a.B - [int]$b.B)
                $maximum = [Math]::Max($dr, [Math]::Max($dg, $db))
                $sum += $dr + $dg + $db
                $count++
                if ($maximum -gt 16) { $above16++ }
                if ($maximum -gt 48) { $above48++ }
                if ($region.name -eq 'all') {
                    $diffImage.SetPixel($x, $y, [Drawing.Color]::FromArgb($maximum,$maximum,$maximum))
                }
            }
        }
        $measurements += @{
            name=$region.name; bounds=@($left,$top,$right,$bottom); pixels=$count
            mean_absolute_rgb_difference=[Math]::Round($sum / (3.0 * $count), 4)
            fraction_max_channel_difference_above_16=[Math]::Round($above16 / [double]$count, 6)
            fraction_max_channel_difference_above_48=[Math]::Round($above48 / [double]$count, 6)
        }
    }
    $receipt = @{
        schema_version=1; kind='chat_edition_visual_comparison'
        timestamp=[DateTime]::UtcNow.ToString('o')
        reference=$referencePath; candidate=$candidatePath
        reference_sha256=(Get-FileHash -LiteralPath $referencePath -Algorithm SHA256).Hash.ToLowerInvariant()
        candidate_sha256=(Get-FileHash -LiteralPath $candidatePath -Algorithm SHA256).Hash.ToLowerInvariant()
        dimensions=@($width,$height); regions=$measurements
        diff_image=$diffPath
        limitations=@('Pixel differences include different content and rendering.','Thresholds 16 and 48 are descriptive bins, not acceptance criteria.','Physical DPI, fullscreen and operator-approved tolerances require separate evidence.')
        acceptance='unassessed'
    }
    $id = [Guid]::NewGuid().ToString('N')
    $jsonTemp = "$jsonPath.$id.tmp"
    $pngTemp = "$diffPath.$id.tmp"
    $diffImage.Save($pngTemp, [Drawing.Imaging.ImageFormat]::Png)
    [IO.File]::WriteAllText($jsonTemp, ($receipt | ConvertTo-Json -Depth 12), [Text.UTF8Encoding]::new($false))
    $null = Get-Content -LiteralPath $jsonTemp -Raw | ConvertFrom-Json
    $verifyImage = [Drawing.Bitmap]::new($pngTemp)
    try {
        if ($verifyImage.Width -ne $width -or $verifyImage.Height -ne $height) { throw 'Invalid diff image.' }
    } finally { $verifyImage.Dispose() }
    [IO.File]::Move($pngTemp, $diffPath)
    [IO.File]::Move($jsonTemp, $jsonPath)
    Write-Output $jsonPath
} finally {
    if ($null -ne $diffImage) { $diffImage.Dispose() }
    $referenceImage.Dispose()
    $candidateImage.Dispose()
    foreach ($temporary in @($jsonTemp, $pngTemp)) {
        if ($temporary -and (Test-Path -LiteralPath $temporary)) { Remove-Item -LiteralPath $temporary }
    }
}
