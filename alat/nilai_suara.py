#!/usr/bin/env python3
"""Membandingkan suara yang keluar dengan yang diucapkan. Pakai: nilai_suara.py <asli.wav> <rekaman.raw> <nama>"""
import subprocess
import sys

import numpy as np
from pystoi import stoi

LAJU = 16000
asli = subprocess.run(
    ["ffmpeg", "-loglevel", "error", "-i", sys.argv[1], "-ar", str(LAJU), "-ac", "1", "-f", "s16le", "-"], capture_output=True, check=True
).stdout
asli = np.frombuffer(asli, "<i2").astype(float)
rekam = np.fromfile(sys.argv[2], "<i2").astype(float)
if len(rekam) < len(asli) or np.abs(rekam).max() < 300:
    print(f"SALAH  {sys.argv[3]}: tidak ada suara (puncak {np.abs(rekam).max() if len(rekam) else 0:.0f}, {len(rekam) / LAJU:.1f} detik)")
    sys.exit(1)
n = 2 ** int(np.ceil(np.log2(len(asli) + len(rekam))))
cocok = np.fft.irfft(np.fft.rfft(rekam, n) * np.conj(np.fft.rfft(asli, n)), n)[: len(rekam) - len(asli) + 1]
geser = int(np.argmax(np.abs(cocok)))
potong = rekam[geser : geser + len(asli)]
mirip = np.corrcoef(asli, potong)[0, 1]
# Jeda suara berubah sedikit-sedikit di tengah jalan, jadi dinilai per potongan 1,5 detik.
nilai = []
for a in range(0, len(asli) - 24000, 24000):
    s = asli[a : a + 24000]
    if np.abs(s).mean() < 200:
        continue
    terbaik = max((stoi(s, r, LAJU) for d in range(-800, 801, 80) if len(r := potong[max(0, a + d) : max(0, a + d) + 24000]) == 24000), default=0)
    nilai.append(terbaik)
tengah = float(np.median(nilai))
baik = tengah > 0.6
print(f"{'BENAR ' if baik else 'SALAH '} {sys.argv[3]}: kejelasan {tengah:.2f} dari 1, kemiripan gelombang {mirip:.2f}, puncak {np.abs(potong).max():.0f}")
sys.exit(0 if baik else 1)
