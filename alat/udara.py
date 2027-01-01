#!/usr/bin/env python3
"""Udara buatan di antara dua emulator: meneruskan UDP sambil menghilangkan dan menunda paket.

Pakai: udara.py <port dengar> <port pusat> <berkas kendali>
Isi berkas kendali: "<persen hilang> <jeda ms>", dibaca ulang terus, jadi bisa diubah saat jalan.
"""
import heapq
import random
import select
import socket
import sys
import time

dengar, pusat, kendali = int(sys.argv[1]), ("127.0.0.1", int(sys.argv[2])), sys.argv[3]
luar = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
luar.bind(("127.0.0.1", dengar))
dalam = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
dalam.bind(("127.0.0.1", 0))
teman, antre, n = None, [], 0
hilang, jeda, baca = 0.0, 0.0, 0.0
hitung = {"lewat": 0, "hilang": 0}
while True:
    kini = time.monotonic()
    if kini - baca > 0.2:
        baca = kini
        try:
            a, b = open(kendali).read().split()
            hilang, jeda = float(a), float(b) / 1000
        except (OSError, ValueError):
            pass
    tunggu = min(0.05, max(0, antre[0][0] - kini)) if antre else 0.05
    for s in select.select([luar, dalam], [], [], tunggu)[0]:
        try:
            isi, dari = s.recvfrom(4096)
        except OSError:
            continue
        if s is luar:
            teman = dari
        if random.random() * 100 < hilang:
            hitung["hilang"] += 1
            continue
        hitung["lewat"] += 1
        n += 1
        heapq.heappush(antre, (time.monotonic() + jeda, n, s is luar, isi))
    while antre and antre[0][0] <= time.monotonic():
        _, _, ke_pusat, isi = heapq.heappop(antre)
        try:
            if ke_pusat:
                dalam.sendto(isi, pusat)
            elif teman:
                luar.sendto(isi, teman)
        except OSError:
            pass
