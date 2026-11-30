"""Score the gathering snow and the falcon reveal with one upright piano.

The soft upright notes are from Simon Dalzell's piano recordings for Versilian
Studios' VSCO 2 Community Edition. The four local FLACs are the first 3.2 s
of dyn1/rr1 samples 010, 014, 018 and 024, tuned by 0, -1, 0 and -2 semitones.
Source: https://github.com/sgossner/VSCO-2-CE/tree/440300901dfe9275fd84e0b7763af1f8443ae62e/Keys/Upright%20Piano
"""
from pathlib import Path
import subprocess
import sys

PIANO = Path(__file__).with_name('piano')
# A single F-add-nine voicing. Key travel offsets are milliseconds.
# The ninth sits quietly above the chord so it reads as colour on one attack.
VOICING = [('F2', 0, 12.0), ('C3', 12, 6.6), ('A3', 28, 17.1), ('G4', 43, 10.0)]
# At frame 321 of the 60 fps cut the wing resolves into a solid silhouette.
LANDING_MS = 5350


def render(path):
    inputs = []
    filters = []
    for index, (key, delay, gain) in enumerate(VOICING):
        inputs.extend(['-i', str(PIANO / f'{key}.flac')])
        filters.append(f'[{index}:a]volume={gain}dB,adelay={delay}:all=1[key{index}]')

    keys = ''.join(f'[key{i}]' for i in range(len(VOICING)))
    filters.append(
        f'{keys}amix=inputs={len(VOICING)}:normalize=0,'
        'highpass=f=42,lowpass=f=3900:p=1,volume=5dB,asplit[resonance][hammers]'
    )
    # Read the ringing strings backwards, without their hammer attacks. Their
    # natural decay becomes a crescendo in the same pitches as the landing.
    filters.append(
        '[resonance]atrim=start=0.16:end=3.14,asetpts=PTS-STARTPTS,'
        'areverse,atempo=0.54,lowpass=f=1450,'
        f"volume='0.36+0.46*min(t/{LANDING_MS / 1000},1)':eval=frame,"
        'afade=t=in:d=1.05:curve=hsin,'
        f'afade=t=out:st={LANDING_MS / 1000}:d=0.12:curve=hsin[swell]'
    )
    filters.append(
        '[hammers]afade=t=out:st=0.705:d=1.75:curve=hsin,atrim=duration=2.455,'
        f'adelay={LANDING_MS}:all=1[landing]'
    )
    filters.append(
        '[swell][landing]amix=inputs=2:normalize=0,apad=whole_dur=10.5[chord]'
    )
    subprocess.run([
        'ffmpeg', '-nostdin', '-v', 'error', '-y', *inputs,
        '-filter_complex', ';'.join(filters), '-map', '[chord]',
        '-ar', '48000', '-ac', '2', '-c:a', 'pcm_s24le', path,
    ], check=True)


if __name__ == '__main__':
    render(sys.argv[1])
