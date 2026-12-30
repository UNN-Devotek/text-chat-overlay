"""Draws the sounds of the overlay. Needs Python 3 and NumPy."""
from pathlib import Path
import wave

import numpy as np

ROOT = Path(__file__).resolve().parent
RATE = 44100
TAU = 2 * np.pi


class Voice:
    def __init__(self, ms, seed):
        self.samples = np.zeros(round(ms * RATE / 1000))
        self.room = 1
        self.cutoff = 16000
        self.rng = np.random.default_rng(seed)

    def add(self, start, hz, gain, decay, *, attack=0.7, bend=0, width=0, hold=0):
        out = self.samples[round(start * RATE / 1000):]
        t = np.arange(len(out)) * (1000 / RATE)
        if width:
            f = np.fft.rfftfreq(len(t), 1 / RATE)
            spectrum = np.fft.rfft(self.rng.normal(size=len(t)))
            x = np.fft.irfft(spectrum * np.exp(-0.5 * ((f - hz) / width)**2), len(t))
            x /= x.std()
        else:
            phase = hz * t + bend * 14 * (1 - np.exp(-t / 14))
            x = np.sin(TAU * phase / 1000)
        env = (1 - np.exp(-t / attack)) * np.exp(-np.maximum(t - hold, 0) / decay)
        out += gain * x * env


    def hit(self, start, gain, bands, stretch=1, pitch=1):
        for hz, width, level, decay in bands:
            self.add(start, hz * pitch, gain * level, decay * stretch, width=width, attack=.38)


KEY = [(880, 190, .24, 9), (1630, 470, .51, 7), (2300, 380, .45, 6),
       (3470, 290, .8, 8), (5100, 950, .34, 4), (8110, 1250, .65, 5)]
TYPE = [(1160, 220, .4, 7), (1790, 320, .42, 8), (2530, 510, .6, 6),
        (3490, 270, .64, 7), (4860, 620, .44, 5), (7400, 1350, .4, 4)]


def cap(v, start, gain):
    v.room = 0
    v.cutoff = None
    shift = v.rng.uniform(.96, 1.04)
    modes = [(3390, .12, 7), (4490, .31, 12), (4930, .64, 14), (5147, .48, 11),
             (5583, .32, 9), (6017, .46, 13), (6341, .39, 10), (7443, .24, 8),
             (8270, .35, 9), (9027, .27, 7), (10718, .22, 6), (13560, .13, 4)]
    for hz, level, decay in modes:
        v.add(start + v.rng.uniform(0, .24), hz * shift, gain * level,
              decay * v.rng.uniform(.84, 1.16), attack=.12)
    v.add(start, 8050, gain * .13, 12, width=3140, attack=.1)


def counter(v, start, gain):
    v.room = .21
    v.cutoff = 3550
    v.hit(start, gain, [(1160, 175, .44, 3), (1970, 290, 1, 2.5), (2540, 320, .57, 3), (3410, 170, .23, 2)])
    v.add(start, v.rng.uniform(1910, 2070), gain, 2.45, attack=.55)


def messages():
    v = Voice(275, 31)
    for t, g, pitch in [(0, .78, 1), (81, 1, .95), (192, .87, 1.04)]:
        v.hit(t, g, KEY, pitch=pitch)
        v.hit(t + 46, g * .28, KEY, .65, pitch)
    yield 'Terminal keys', v

    v = Voice(126, 32)
    v.room = 0
    v.cutoff = 4400
    for t in [0, 68]:
        v.hit(t, 1, [(1430, 190, 1, 2.6), (2510, 350, .78, 2.6), (3600, 700, .23, 2)])
    yield 'Terminal scroll', v

    v = Voice(76, 33)
    v.hit(0, .15, KEY)
    v.hit(12, 1, [(380, 140, .15, 11), (1630, 240, .72, 9), (2930, 740, .51, 6),
                  (5740, 750, .52, 5), (8330, 1900, .8, 5)])
    v.add(14, 1350, .081, 31, width=1900)
    yield 'Menu tick', v

    v = Voice(191, 35)
    for t, g in [(0, .81), (44, 1), (115, .41)]:
        cap(v, t, g)
    yield 'Bottle cap', v

    v = Voice(82, 80)
    counter(v, 0, 1)
    yield 'Geiger ticks', v

    v = Voice(112, 36)
    v.room = .25
    v.cutoff = 4700
    for t, g in [(0, .78), (36, 1)]:
        v.hit(t, g, [(745, 160, .53, 11), (1250, 370, .65, 8), (2560, 630, .33, 5)])
    yield 'Relay switch', v

    v = Voice(326, 37)
    for t, g, pitch in [(0, .72, .98), (96, .92, 1.05), (173, .79, 1), (264, .91, .94)]:
        v.hit(t, g, TYPE, pitch=pitch)
        v.hit(t + 8, g * .42, TYPE, .65, pitch)
        v.add(t, 3420 * pitch, g * .24, 12)
    yield 'Typewriter', v


def signal(alert):
    v = Voice(256, 38)
    v.room = .15
    v.cutoff = 3650
    for start, hz, length in [(0, 1975, 84), (106, 1975 if alert else 2970, 86 if alert else 52)]:
        v.add(start, hz, 1, 6, hold=length, attack=1.6)
        v.add(start, 1320, .17, 6, hold=length, attack=2)
        v.add(start, 3290, .16, 5, hold=length, attack=2)
        v.add(start, hz, .008, 7, width=170, hold=length)
    return v


def notifications():
    yield 'Terminal confirm', signal(False)
    yield 'Terminal alert', signal(True)

    v = Voice(301, 61)
    for t, g in [(0, .79), (38, .89), (71, .89), (122, .9), (156, .88), (204, .79), (243, .49)]:
        cap(v, t, g)
    yield 'Bottle caps', v

    v = Voice(380, 68)
    for t in [0, 36, 63, 115, 149, 178, 240, 266, 304, 343]:
        counter(v, t, v.rng.uniform(.66, 1))
    yield 'Geiger burst', v

    v = Voice(501, 42)
    for t, g in [(0,.8), (76,.66), (139,.94), (211,.65), (283,1), (338,.52), (407,.45), (465,.88)]:
        v.hit(t, g, KEY, 1.08)
        v.hit(t + 26, g * .31, TYPE)
    yield 'Teletype', v

    v = Voice(312, 43)
    for t, g in [(0,.5), (22,.41), (83,.62), (103,.96), (135,1), (201,.23), (244,.12)]:
        v.hit(t, g, [(900, 250, .39, 19), (1600, 510, .55, 22),
                     (2610, 650, .68, 21), (4440, 1300, .45, 16), (7100, 940, .23, 10)])
    yield 'Radio tune', v

    v = Voice(498, 44)
    v.hit(0, .54, KEY, 1.5)
    v.add(0, 7390, .9, 8, width=2700)
    for hz, gain, decay in [(5211, .57, 141), (3370, .22, 96), (9710, .36, 67), (12350, .42, 52)]:
        v.add(0, hz, gain, decay, attack=1.4)
    yield 'Brass bell', v


def levels(x):
    n = 1 << (len(x) + RATE).bit_length()
    f2 = np.fft.rfftfreq(n, 1 / RATE)**2
    weight = 1.259 * 12194**2 * f2**2 / (
        (f2 + 20.6**2) * np.sqrt((f2 + 107.7**2) * (f2 + 737.9**2)) * (f2 + 12194**2))
    y = np.fft.irfft(np.fft.rfft(x, n) * weight, n)
    energy = np.cumsum(np.roll(y, RATE // 2)**2)

    def maximum(ms):
        size = round(ms * RATE / 1000)
        return 10 * np.log10(np.max(energy[size:] - energy[:-size]) / size)

    return np.array([10 * np.log10(energy[-1] / len(x)), maximum(400), maximum(10),
                     20 * np.log10(np.max(abs(x)))])


def render(v, target, transient, ceiling):
    x = v.samples.copy()
    t = np.arange(len(x)) * 1000 / RATE
    fade = np.sin(np.pi / 2 * np.minimum(1, np.minimum(t / .35, t[::-1] / 12)))**2
    for delay, level in [(7.3, .085), (13.2, .055), (22.7, .035)]:
        n = round(delay * RATE / 1000)
        x[n:] += v.room * level * x[:-n]
    if v.cutoff:
        f = np.fft.rfftfreq(len(x), 1 / RATE)
        response = (1 - .19 * np.exp(-.5 * ((f - 3450) / 1240)**2)) / (1 + (f / v.cutoff)**22)
        x = np.fft.irfft(np.fft.rfft(x) * response, len(x))
        limit = np.max(abs(x)) * (1.8 if v.cutoff == 3650 else .38)
        x = limit * np.tanh(x / limit)
    y = (x - np.average(x, weights=fade)) * fade
    _, moment, short, peak = levels(y)
    y *= 10**(min(target - moment, transient - short, ceiling - peak) / 20)
    pcm = np.rint(y * 32768).astype(np.int32)
    residual = int(pcm.sum())
    pcm[50:50 + abs(residual)] -= np.sign(residual)
    assert np.max(np.abs(pcm)) <= 23197
    assert pcm.sum() == pcm[0] == pcm[-1] == 0
    return pcm.astype('<i2')


def save(path, pcm):
    with wave.open(str(path), 'wb') as out:
        out.setparams((1, 2, RATE, 0, 'NONE', 'NONE'))
        out.writeframes(pcm.tobytes())


def main():
    files = {'Typewriter': 'typewriter-key', 'Terminal keys': 'terminal-key'}
    offsets = {'Relay switch': -3, 'Bottle caps': -1, 'Geiger burst': -2, 'Brass bell': -2}
    for folder, bank, target, transient, ceiling in [
            ('message', messages, -32.3, -19.1, -9), ('notification', notifications, -20.1, -12.3, -6)]:
        (ROOT / folder).mkdir(exist_ok=True)
        for name, voice in bank():
            file = files.get(name, name.lower().replace(' ', '-')) + '.wav'
            save(ROOT / folder / file, render(voice, target + offsets.get(name, 0), transient, ceiling))


if __name__ == '__main__':
    main()
