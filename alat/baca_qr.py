#!/usr/bin/env python3
"""Membaca kode QR dari tangkapan layar, dengan pembaca yang bukan dari aplikasinya."""
import sys

import cv2

gambar = cv2.imread(sys.argv[1])
for skala in (1, 0.5, 0.75, 1.5):
    isi, *_ = cv2.QRCodeDetector().detectAndDecode(cv2.resize(gambar, None, fx=skala, fy=skala))
    if isi:
        print(isi)
        sys.exit()
sys.exit("QR tidak terbaca")
