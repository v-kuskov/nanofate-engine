$ErrorActionPreference = 'Stop'

$root = Join-Path $PSScriptRoot "../../.."
$sound = Join-Path $root "data/sound"

New-Item -ItemType Directory -Force -Path $sound | Out-Null

function New-Sound {
    param([string]$Name, [string[]]$Arguments)
    $path = Join-Path $sound $Name
    & ffmpeg -y -hide_banner -loglevel error @Arguments $path
    if ($LASTEXITCODE -ne 0) {
        Write-Host "fail ${Name}: ffmpeg failed"
        exit 1
    }
}

# The sine source has amplitude 1/8 of full scale. The volume filter makes it 0.5.
$gain = 'volume=4'

New-Sound -Name 'tone_mono_44100.wav' -Arguments @(
    '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=44100:duration=0.5',
    '-af', $gain, '-ac', '1', '-c:a', 'pcm_s16le')

# The FLAC twin transcodes the WAV, so both files carry the same audio.
New-Sound -Name 'tone_mono_44100.flac' -Arguments @(
    '-i', (Join-Path $sound 'tone_mono_44100.wav'), '-c:a', 'flac', '-sample_fmt', 's16')

New-Sound -Name 'tone_stereo_44100.wav' -Arguments @(
    '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=44100:duration=0.5',
    '-f', 'lavfi', '-i', 'sine=frequency=880:sample_rate=44100:duration=0.5',
    '-filter_complex', "[0:a][1:a]amerge=inputs=2,${gain}[a]", '-map', '[a]', '-ac', '2', '-c:a', 'pcm_s16le')

New-Sound -Name 'tone_mono_22050.wav' -Arguments @(
    '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=22050:duration=0.5',
    '-af', $gain, '-ac', '1', '-c:a', 'pcm_s16le')

New-Sound -Name 'tone_stereo_48000.flac' -Arguments @(
    '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=48000:duration=0.5',
    '-f', 'lavfi', '-i', 'sine=frequency=880:sample_rate=48000:duration=0.5',
    '-filter_complex', "[0:a][1:a]amerge=inputs=2,${gain}[a]", '-map', '[a]', '-ac', '2', '-c:a', 'flac', '-sample_fmt', 's16')

New-Sound -Name 'tone_mono_44100_24bit.wav' -Arguments @(
    '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=44100:duration=0.5',
    '-af', $gain, '-ac', '1', '-c:a', 'pcm_s24le')

# The burst lasts 5 ms. The pad adds silence up to 50 ms.
New-Sound -Name 'burst_mono_48000.wav' -Arguments @(
    '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=48000:duration=0.005',
    '-af', "${gain},apad=whole_dur=0.05", '-ac', '1', '-c:a', 'pcm_s16le')

New-Sound -Name 'silence_mono_44100.wav' -Arguments @(
    '-f', 'lavfi', '-i', 'anullsrc=r=44100:cl=mono', '-t', '0.5',
    '-ac', '1', '-c:a', 'pcm_s16le')

$expected = @(
    @{ Name = 'tone_mono_44100.wav'; SampleRate = 44100; Channels = 1; Bits = 16 }
    @{ Name = 'tone_mono_44100.flac'; SampleRate = 44100; Channels = 1; Bits = 16 }
    @{ Name = 'tone_stereo_44100.wav'; SampleRate = 44100; Channels = 2; Bits = 16 }
    @{ Name = 'tone_mono_22050.wav'; SampleRate = 22050; Channels = 1; Bits = 16 }
    @{ Name = 'tone_stereo_48000.flac'; SampleRate = 48000; Channels = 2; Bits = 16 }
    @{ Name = 'tone_mono_44100_24bit.wav'; SampleRate = 44100; Channels = 1; Bits = 24 }
    @{ Name = 'burst_mono_48000.wav'; SampleRate = 48000; Channels = 1; Bits = 16 }
    @{ Name = 'silence_mono_44100.wav'; SampleRate = 44100; Channels = 1; Bits = 16 }
)

$failed = $false

foreach ($fixture in $expected) {
    $path = Join-Path $sound $fixture.Name
    if (-not (Test-Path $path)) {
        Write-Host "fail $($fixture.Name): file is missing"
        $failed = $true
        continue
    }
    $probe = & ffprobe -v error -select_streams a:0 -show_entries stream=sample_rate,channels,bits_per_sample,bits_per_raw_sample -of default=noprint_wrappers=1 $path
    if ($LASTEXITCODE -ne 0) {
        Write-Host "fail $($fixture.Name): ffprobe failed"
        $failed = $true
        continue
    }
    $values = @{}
    foreach ($line in $probe) {
        $key, $value = $line -split '=', 2
        $values[$key] = $value
    }
    $bits = $values['bits_per_raw_sample']
    if ($bits -eq 'N/A' -or [int]$bits -eq 0) {
        $bits = $values['bits_per_sample']
    }
    $actual = @{ SampleRate = [int]$values['sample_rate']; Channels = [int]$values['channels']; Bits = [int]$bits }
    $mismatch = @()
    foreach ($field in 'SampleRate', 'Channels', 'Bits') {
        if ($actual[$field] -ne $fixture[$field]) {
            $mismatch += "$field is $($actual[$field]), expected $($fixture[$field])"
        }
    }
    if ($mismatch.Count -gt 0) {
        Write-Host "fail $($fixture.Name): $($mismatch -join '; ')"
        $failed = $true
    } else {
        Write-Host "ok $($fixture.Name)"
    }
}

if ($failed) {
    Write-Host "fail: the sound fixtures do not match the specification"
    exit 1
}

Write-Host "ok: all $($expected.Count) sound fixtures match the specification"
