# Memakai layar emulator seperti jari. Dipanggil dengan `. alat/layar.sh` setelah $out diisi.
# Semua fungsi memakai emulator di $S, misalnya S=emulator-5554.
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
# Mengetuk teks yang tampil. Menunggu sampai 10 detik kalau belum muncul.
klik() {
  local at=""
  for _ in 1 2 3 4 5; do
    at=$(letak "$1")
    [ -n "$at" ] && { a shell input tap $at; return 0; }
    sleep 1
  done
  echo "TIDAK KETEMU di $S: $1"
  return 1
}
tahan() {
  local at; at=$(letak "$1")
  [ -n "$at" ] && a shell input swipe $at $at "$2"
}
tulisan() { dump | grep -oE '(text|content-desc)="[^"]+"' | sed -E 's/^[a-z-]+="(.*)"/\1/' | awk '!x[$0]++'; }
