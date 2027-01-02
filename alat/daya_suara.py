#!/usr/bin/env python3
"""Membaca keras suara yang keluar dari Android, dari catatan daya sinyal di dumpsys media.audio_flinger.

Pakai: adb shell dumpsys media.audio_flinger | daya_suara.py "<jam HP: BB-HH JJ:MM:DD>" <detik>
Mencetak berapa detik yang berbunyi (di atas -45 dB) dalam sekian detik terakhir, dan rata-rata kerasnya.
Android mencatat satu angka per detik untuk tiap keluaran suara.
"""
import re
import sys
from datetime import datetime, timedelta

bentuk = "%Y-%m-%d %H:%M:%S"
kini, lama = datetime.strptime("2024-" + sys.argv[1].strip(), bentuk), float(sys.argv[2])
bunyi, keluaran, di_catatan = {}, False, False
for b in sys.stdin:
    if "put thread" in b:
        keluaran = b.lstrip().startswith("Output thread")
    if "Signal power history" in b:
        di_catatan = keluaran and "1000.0 ms" in b
        continue
    m = re.match(r"\s*(\d\d-\d\d \d\d:\d\d:\d\d)\.\d+:(.*)", b)
    if di_catatan and m:
        awal = datetime.strptime("2024-" + m[1], bentuk)
        for i, d in enumerate(re.findall(r"-?\d+\.\d+", re.sub(r"sum\(.*", "", m[2]))):
            t = awal + timedelta(seconds=i)
            if kini - timedelta(seconds=lama) <= t <= kini + timedelta(seconds=1) and float(d) > -45:
                bunyi[t] = max(float(d), bunyi.get(t, -99))
print(len(bunyi), round(sum(bunyi.values()) / len(bunyi)) if bunyi else "-")
