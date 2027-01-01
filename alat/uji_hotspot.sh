#!/usr/bin/env bash
# Hotspot dari aplikasi, gabung lewat WiFi sungguhan di antara dua emulator, lalu suara dari mikrofon ke pengeras suara.
# Pakai: alat/uji_hotspot.sh <apk> <folder hasil>
set -uo pipefail
cd "$(dirname "$0")/.."
apk=$1 out=$2
. alat/layar.sh
trap 'kill $udara ${b1:-} ${b2:-} 2>/dev/null' EXIT
espeak-ng -v id -s 140 -w /tmp/p.wav "Halo Budi, aku ada di belakang kamu. Kita berhenti dulu di pom bensin depan, sebelah kiri. Hati hati ada truk besar di tikungan."
espeak-ng -v id -s 150 -p 70 -w /tmp/q.wav "Oke Sari, aku tunggu di depan warung. Jangan terlalu cepat, jalannya licin habis hujan."
pasang

echo "== hotspot dari aplikasi"
# Chip WiFi emulator cuma bisa satu peran, jadi WiFi biasanya dimatikan dulu. HP sungguhan umumnya bisa dua.
S=$A
a shell cmd wifi set-wifi-enabled disabled; sleep 3
klik "Buat rombongan"
sleep 8
shot 03-hotspot 0
t=$(tulisan)
kode=
if grep -q "Teman memindai ini" <<< "$t"; then
  benar "hotspot aplikasi menyala"
  kode=$(python3 alat/baca_qr.py "$out/03-hotspot.png")
  echo "$kode" | sed -E 's/&(k|s|w)=[^&]*/\&\1=(ada)/g'
  a shell dumpsys wifi 2>/dev/null | grep -iE "mBand|mApBand|frequency=|SoftApInfo" | head -4 | cut -c1-200
else
  echo "CATATAN hotspot aplikasi tidak menyala: $(grep -m1 -iE "hotspot|saluran" <<< "$t")"
  a logcat -d | grep -iE "Konvoiku *:|softap|lohs|LocalOnly|HalDevMgr" | tail -12 | cut -c1-200
fi
if [ -n "$kode" ]; then
  S=$B
  a shell "am start -a android.intent.action.VIEW -d '$kode'" > /dev/null
  sleep 2
  klik Gabung
  for i in $(seq 12); do
    sleep 3
    t=$(tulisan)
    grep -q "Suara lancar" <<< "$t" && break
    [ $i = 3 ] && { shot 04-tanya-wifi 0; echo "$t" | head -20; }
    for k in Connect AndroidShare Hubungkan; do grep -q "^$k" <<< "$t" && { klik "$k"; break; }; done
  done
  shot 05-lewat-hotspot 0
  if grep -q "Suara lancar" <<< "$t"; then benar "gabung lewat hotspot aplikasi"; lewat=hotspot; else
    echo "CATATAN belum tersambung lewat hotspot"; echo "$t" | head -20
    a logcat -d | grep -iE "Konvoiku *:|WifiNetworkFactory" | tail -15 | cut -c1-200
  fi
fi

if [ "${lewat:-}" = hotspot ]; then
  echo "== hotspot hilang lalu disambung lagi"
  # WiFi HP teman dimatikan sebentar, seperti keluar jangkauan.
  a shell cmd wifi set-wifi-enabled disabled; sleep 8
  shot 06-hilang 0
  ada "putusnya kelihatan" "Suara terputus" "$(tulisan)"
  a shell cmd wifi set-wifi-enabled enabled
  for i in $(seq 15); do sleep 3; t=$(tulisan); grep -q "Suara lancar" <<< "$t" && break; done
  if grep -q "Suara lancar" <<< "$t"; then benar "tersambung lagi sendiri setelah $((i * 3)) detik"; else
    echo "CATATAN belum tersambung lagi dalam 45 detik"; echo "$t" | head; a logcat -d | grep -iE "Konvoiku *:|WifiNetworkFactory" | tail -15 | cut -c1-200
  fi
  shot 07-sambung-lagi 0
else
  echo "== suara dicoba lewat jaringan biasa"
  for S in $B $A; do tahan "Tahan untuk selesai" 1700; sleep 3; a shell input keyevent BACK; a shell input keyevent BACK; a shell am start -n $app/id.konvoiku.app.MainActivity > /dev/null 2>&1; done
  S=$A; a shell cmd wifi set-wifi-enabled enabled; sleep 8
  klik "Pakai router atau WiFi yang sama"; sleep 4; shot 05-qr 0
  kode=$(python3 alat/baca_qr.py "$out/05-qr.png" | sed -E 's/&a=[^&]*//; s/$/\&a=10.0.2.2/')
  adb -s $A emu redir add udp:47770:47770
  S=$B; a shell "am start -a android.intent.action.VIEW -d '$kode'" > /dev/null; sleep 2; klik Gabung; sleep 5
  ada "tersambung" "Suara lancar" "$(tulisan)"
fi

echo "== suara sungguhan dari mikrofon ke pengeras suara"
python3 alat/suara_emulator.py 8556 bicara /tmp/p.wav & b1=$!
sleep 4
python3 alat/suara_emulator.py 8554 rekam /tmp/dengarA.raw 14
python3 alat/nilai_suara.py /tmp/p.wav /tmp/dengarA.raw "Budi mendengar Sari" || gagal=1
kill $b1
python3 alat/suara_emulator.py 8554 bicara /tmp/q.wav & b2=$!
sleep 4
python3 alat/suara_emulator.py 8556 rekam /tmp/dengarB.raw 14
python3 alat/nilai_suara.py /tmp/q.wav /tmp/dengarB.raw "Sari mendengar Budi" || gagal=1
echo "== lagi dengan layar mati"
for S in $A $B; do a shell input keyevent 223; done; sleep 15
python3 alat/suara_emulator.py 8556 rekam /tmp/dengarB2.raw 14
python3 alat/nilai_suara.py /tmp/q.wav /tmp/dengarB2.raw "Sari mendengar Budi, layar mati" || gagal=1
cp /tmp/dengar*.raw "$out/"
for S in $A $B; do a shell input keyevent 224; a shell wm dismiss-keyguard; tahan "Tahan untuk selesai" 1700; sleep 2; tulisan | grep -E "Bagus sampai|Total|putus|Jarak|Menit"; done
periksa_mati
exit $gagal
