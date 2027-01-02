#!/usr/bin/env python3
"""Membaca kode QR dari tangkapan layar, dengan pembaca yang bukan dari aplikasinya."""
import sys

import cv2

gambar = cv2.imread(sys.argv[1], cv2.IMREAD_GRAYSCALE)
# Pembaca OpenCV kadang gagal di satu ukuran padahal kodenya bersih, jadi dicoba di beberapa ukuran.
for skala in (1, 0.5, 0.75, 1.5, 0.6, 0.4, 0.9, 1.2, 2):
    g = cv2.resize(gambar, None, fx=skala, fy=skala, interpolation=cv2.INTER_AREA if skala < 1 else cv2.INTER_CUBIC)
    for coba in (g, cv2.threshold(g, 0, 255, cv2.THRESH_BINARY + cv2.THRESH_OTSU)[1]):
        isi, *_ = cv2.QRCodeDetector().detectAndDecode(coba)
        if isi:
            print(isi)
            sys.exit()
print("QR tidak terbaca", file=sys.stderr)
sys.exit(1)
