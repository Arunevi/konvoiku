#!/usr/bin/env python3
"""Mikrofon dan pengeras suara emulator lewat gRPC.

Pakai: suara_emulator.py <port> bicara <ucapan.wav>            bicara terus sampai dihentikan
       suara_emulator.py <port> rekam <keluar.raw> <detik>     merekam yang keluar dari pengeras suara
"""
import subprocess
import sys
import time

sys.path.insert(0, "/tmp/grpc")
import emulator_controller_pb2 as pb  # noqa: E402
import emulator_controller_pb2_grpc as layanan  # noqa: E402
import grpc  # noqa: E402

LAJU = 16000
bentuk = pb.AudioFormat(samplingRate=LAJU, channels=pb.AudioFormat.Mono, format=pb.AudioFormat.AUD_FMT_S16)
kepala = layanan.EmulatorControllerStub(grpc.insecure_channel(f"localhost:{sys.argv[1]}"))
if sys.argv[2] == "bicara":
    pcm = subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-i", sys.argv[3], "-ar", str(LAJU), "-ac", "1", "-f", "s16le", "-"], capture_output=True, check=True
    ).stdout + bytes(LAJU)

    def aliran():
        potong, i, mulai = LAJU * 2 // 50, 0, time.monotonic()
        while True:
            a = i * potong % len(pcm)
            yield pb.AudioPacket(format=bentuk, timestamp=int(time.time() * 1e6), audio=pcm[a : a + potong])
            i += 1
            time.sleep(max(0, mulai + i * 0.02 - time.monotonic()))

    while True:
        try:
            kepala.injectAudio(aliran())
        except grpc.RpcError as e:
            print("mikrofon:", e.code(), e.details(), flush=True)
        time.sleep(2)
else:
    isi, batas = bytearray(), time.monotonic() + float(sys.argv[4])
    try:
        for p in kepala.streamAudio(bentuk, timeout=float(sys.argv[4])):
            isi += p.audio
            if time.monotonic() > batas:
                break
    except grpc.RpcError as e:
        if e.code() != grpc.StatusCode.DEADLINE_EXCEEDED:
            print("pengeras:", e.code(), e.details(), flush=True)
    open(sys.argv[3], "wb").write(isi)
