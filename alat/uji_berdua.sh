#!/usr/bin/env bash
# Perjalanan dua HP dengan aplikasi yang sebenarnya: gabung, menjauh, putus, kembali, lalu hasilnya.
# Pakai: alat/uji_berdua.sh <apk> <folder hasil>
set -uo pipefail
cd "$(dirname "$0")/.."
apk=$1 out=$2
. alat/layar.sh
trap 'kill $udara 2>/dev/null' EXIT

posisi() { adb -s $1 emu geo fix "$(python3 -c "print(106.827153)")" "$(python3 -c "print(-6.175392 + $2 / 111194.9)")" > /dev/null; }

pasang
echo "== dua HP di satu jaringan"
klik "Pakai router atau WiFi yang sama"
sleep 4
shot 05-qr 0
kode=$(python3 alat/baca_qr.py "$out/05-qr.png")
ada "QR di layar terbaca" "^konvoiku://gabung" "${kode%%&k=*}"
# Emulator tidak saling terhubung. Paketnya dibelokkan lewat udara buatan di komputer.
adb -s $A emu redir add udp:47770:47770
echo "0 4" > /tmp/udara
python3 alat/udara.py 47771 47770 /tmp/udara & udara=$!
kode=$(sed -E 's/&a=[^&]*//; s/&p=[0-9]+/\&p=47771/; s/$/\&a=10.0.2.2/' <<< "$kode")
S=$B
a shell "am start -a android.intent.action.VIEW -d '$kode'" > /dev/null
shot 06-yakin 2
klik Gabung
posisi $A 0; posisi $B 10
sleep 8
shot 07-teman 0
t=$(tulisan); ada "Sari melihat Budi tersambung" "^Budi$" "$t"; ada "suaranya lancar" "Suara lancar" "$t"
S=$A; shot 08-pusat 0
t=$(tulisan); ada "Budi melihat Sari tersambung" "^Sari$" "$t"; ada "jaraknya 10 meter" "^(9|10|11) m$" "$t"

echo "== layar mati, menjauh 4 meter per detik, putus setelah 90 m, lalu kembali"
for S in $A $B; do a shell input keyevent 223; done
m=10 arah=4
for i in $(seq 50); do
  mulai=$(date +%s%N)
  m=$((m + arah)); [ $m -ge 110 ] && arah=-4
  if [ $m -gt 90 ]; then echo "100 4"; elif [ $m -gt 60 ]; then echo "15 8"; else echo "0 4"; fi > /tmp/udara
  posisi $A 0 & posisi $B $m & wait %% 2>/dev/null
  if [ $i = 24 ]; then
    for S in $B; do a shell input keyevent 224; a shell wm dismiss-keyguard; shot 09-putus 1; a shell input keyevent 223; done
  fi
  sisa=$((1000000000 - $(date +%s%N) + mulai)); [ $sisa -gt 0 ] && sleep "0.$(printf %09d $sisa)"
done
echo "0 4" > /tmp/udara
for S in $A $B; do a shell input keyevent 224; a shell wm dismiss-keyguard; done
sleep 3
S=$A; shot 10-kembali 0
ada "tersambung lagi setelah layar mati" "Suara lancar" "$(tulisan)"
klik "Bisukan mikrofon"; shot 11-bisu 1
S=$B; ada "Sari tahu Budi bisu" "Mikrofonnya mati" "$(sleep 2; tulisan)"
a shell cmd uimode night yes; shot 12-gelap 2; a shell cmd uimode night no; sleep 1
S=$A; klik "Mikrofon mati, ketuk untuk bicara"
for S in $B $A; do
  tahan "Tahan untuk selesai" 1700
  sleep 3
  n=$([ $S = $A ] && echo A || echo B)
  shot 13-hasil-$n 0
  t=$(tulisan); echo "$t"
  ada "hasil di $n" "^Bagus sampai" "$t"
  ada "putusnya tercatat di $n" "^Putus 1 kali" "$t"
  a shell input swipe 500 1500 500 500 300; shot 14-hasil-bawah-$n 1; tulisan | grep -E "Layar mati|membekukan|Putus|tersambung lagi" || true
done
S=$A
klik Bagikan; shot 15-bagikan 3; a shell input keyevent BACK; sleep 1
klik Kembali; shot 16-riwayat 1.5

echo "== pemindai QR"
klik "Gabung lewat QR"; shot 17-pindai 4
a shell input keyevent BACK; sleep 1

echo "== aplikasi dimatikan paksa di tengah jalan"
klik "Pakai router atau WiFi yang sama"; sleep 6
a shell am force-stop $app; sleep 1
a shell am start -W -n $app/id.konvoiku.app.MainActivity > /dev/null; sleep 2
a shell input swipe 500 1800 500 600 300; shot 18-mati-paksa 1
ada "perjalanan yang mati paksa ditandai" "Berhenti sendiri" "$(tulisan)"

periksa_mati
exit $gagal
