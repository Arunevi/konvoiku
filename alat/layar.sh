# Memakai layar emulator seperti jari. Dipanggil dengan `. alat/layar.sh` setelah $apk dan $out diisi.
# Semua fungsi memakai emulator di $S, yaitu $A (HP pusat) atau $B (HP teman).
app=id.konvoiku.app
A=emulator-5554 B=emulator-5556
gagal=0
udara=
mkdir -p "$out"
benar() { echo "BENAR  $1"; }
salah() { echo "SALAH  $1"; gagal=1; }
ada() { if grep -qE "$2" <<< "$3"; then benar "$1"; else salah "$1 (dicari: $2)"; echo "$3" | head -40; fi; }
a() { adb -s "$S" "$@"; }
# Menyimpan gambar layar, dan langsung memeriksa susunannya.
shot() {
  sleep "${2:-1.2}"
  a exec-out screencap -p > "$out/$1.png"
  dump | python3 alat/periksa_layar.py "$1" 1080 2400 420
}
dump() { a shell "uiautomator dump /sdcard/layar.xml >/dev/null 2>&1; cat /sdcard/layar.xml"; }
letak() {
  dump | python3 -c '
import re, sys
semua = re.findall(r"<node [^>]*>", sys.stdin.read())
nama = r"(text|content-desc)=\"" + re.escape(sys.argv[1])
for n in [n for n in semua if re.search(nama + "\"", n)] + [n for n in semua if re.search(nama, n)]:
    a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups())
    print((a + c) // 2, (b + d) // 2)
    break' "$1"
}
# Mengetuk teks yang tampil. Kalau belum ada, menunggu sambil menggulir ke bawah.
klik() {
  local at=""
  for _ in 1 2 3 4 5; do
    at=$(letak "$1")
    [ -n "$at" ] && { a shell input tap $at; return 0; }
    sleep 1
    a shell input swipe 540 1700 540 1100 250
  done
  echo "TIDAK KETEMU di $S: $1"
  return 1
}
tahan() {
  local at; at=$(letak "$1")
  [ -n "$at" ] && a shell input swipe $at $at "$2"
}
tulisan() { dump | grep -oE '(text|content-desc)="[^"]+"' | sed -E 's/^[a-z-]+="(.*)"/\1/' | awk '!x[$0]++'; }

# Memasang aplikasi di dua emulator, memberi izin, dan mengisi nama: Budi di A, Sari di B.
pasang() {
  for S in $A $B; do
    a install -r "$apk" > /dev/null || exit 1
    a logcat -c
    a shell settings put secure navigation_mode 2 2>/dev/null
    a shell cmd location set-location-enabled true
    a shell am start -W -n $app/id.konvoiku.app.MainActivity | grep TotalTime
  done
  S=$A; shot 01-awal 2
  for S in $A $B; do
    for p in RECORD_AUDIO ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION NEARBY_WIFI_DEVICES POST_NOTIFICATIONS CAMERA; do a shell pm grant $app android.permission.$p; done
    a shell dumpsys deviceidle whitelist +$app > /dev/null
    a shell am start -n $app/id.konvoiku.app.MainActivity > /dev/null 2>&1
    sleep 1
    klik Nama; sleep 1
    a shell input text "$([ $S = $A ] && echo Budi || echo Sari)"
    sleep 1
    # Papan ketiknya ditutup, supaya tidak menutupi tombol. BACK hanya ditekan kalau papan ketiknya memang terbuka.
    a shell dumpsys input_method | grep -q "mInputShown=true" && a shell input keyevent 4
    sleep 1
  done
  S=$A; shot 02-siap 1
}
periksa_mati() {
  for S in $A $B; do
    a logcat -d > "$out/logcat-$S.txt"
    grep -E " Konvoiku *:" "$out/logcat-$S.txt" | sed -E 's/(k|s|w)=[^& ]*/\1=(ada)/g' | head -20
    if grep -E "FATAL EXCEPTION|Fatal signal|ANR in $app" "$out/logcat-$S.txt"; then
      grep -A30 -E 'FATAL EXCEPTION|Fatal signal' "$out/logcat-$S.txt" | head -60
      gagal=1
    fi
  done
}
# Menggambar layar $1 dan membaca QR-nya ke $kode. Kalau layarnya masih bergerak saat digambar, dicoba lagi.
ambil_qr() {
  for _ in 1 2 3; do
    shot "$1" 1
    kode=$(python3 alat/baca_qr.py "$out/$1.png") && return 0
  done
  return 1
}
