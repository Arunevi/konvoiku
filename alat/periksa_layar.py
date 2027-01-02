#!/usr/bin/env python3
"""Memeriksa susunan layar dari uiautomator: tulisan yang bertumpuk, keluar layar, atau tombol yang terlalu kecil.

Pakai: adb shell cat layar.xml | periksa_layar.py <nama layar> <lebar> <tinggi> <dpi>
"""
import re
import sys

nama, lebar, tinggi, dpi = sys.argv[1], *map(int, sys.argv[2:5])
tulisan, tombol = [], []
for n in re.findall(r"<node [^>]*>", sys.stdin.read()):
    k = tuple(map(int, re.search(r'bounds="\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]"', n).groups()))
    isi = re.search(r' text="([^"]*)"', n)[1]
    if k[2] <= k[0] or k[3] <= k[1]:
        continue
    if isi:
        tulisan.append((isi, k))
    if 'clickable="true"' in n and 'enabled="true"' in n:
        tombol.append((isi or re.search(r'content-desc="([^"]*)"', n)[1] or "?", k))
masalah = []
for i, (a, x) in enumerate(tulisan):
    if x[0] < 0 or x[2] > lebar:
        masalah.append(f"keluar layar: {a[:40]} {x}")
    for b, y in tulisan[i + 1 :]:
        l, t = min(x[2], y[2]) - max(x[0], y[0]), min(x[3], y[3]) - max(x[1], y[1])
        if l > 4 and t > 4:
            masalah.append(f"bertumpuk: {a[:30]} / {b[:30]} ({l}x{t})")
for a, x in tombol:
    # Yang terpotong tepi gulir tidak dihitung.
    if (x[3] - x[1]) * 160 / dpi < 46 and x[3] < tinggi * 0.7:
        masalah.append(f"tombol kecil: {a[:40]} {(x[3] - x[1]) * 160 // dpi} dp")
print(f"{'SUSUNAN' if masalah else 'RAPI   '} {nama}: {len(tulisan)} tulisan, {len(tombol)} tombol" + "".join("\n  " + m for m in masalah))
