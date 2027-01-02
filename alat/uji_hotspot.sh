#!/usr/bin/env bash
# Hotspot dari aplikasi, gabung lewat WiFi sungguhan di antara dua emulator, lalu suara dari mikrofon ke pengeras suara.
# Pakai: alat/uji_hotspot.sh <apk> <folder hasil>
set -uo pipefail
cd "$(dirname "$0")/.."
apk=$1 out=$2
. alat/layar.sh
# Mikrofon emulator diganti nada buatan dari dalam Android, dan keluarannya tidak menunggu kartu suara komputer.
# Yang diuji tetap jalur aslinya: AudioRecord di satu HP, hotspot, lalu AudioTrack di HP lain.
for S in $A $B; do
  a root > /dev/null; sleep 2; a wait-for-device
  a shell 'setprop ro.boot.audio.tinyalsa.simulate_input 1; setprop ro.boot.audio.tinyalsa.ignore_output 1
    for h in vendor.audio-hal vendor.audio-hal-aidl audioserver; do [ "$(getprop init.svc.$h)" = running ] && setprop ctl.restart $h; done'
  a shell "ls /vendor/lib64/hw /vendor/bin/hw | grep -i audio | tr '\n' ' '; getprop | grep -E 'init.svc.*audio|boot.audio'"
done
sleep 5
# Opus mengecilkan nada yang terus sama, karena dianggap suara latar. Volume telepon dibuat penuh supaya tetap terbaca.
for S in $A $B; do a shell cmd media_session volume --stream 0 --set 15 | tail -1; done
# bunyi <ya|tidak> <keterangan>: apakah suara teman keluar dari HP $S dalam 6 detik terakhir.
bunyi() {
  local n db
  sleep 8
  read -r n db < <(a shell dumpsys media.audio_flinger | python3 alat/daya_suara.py "$(a shell date '+%m-%d\ %H:%M:%S')" 6)
  if { [ "$1" = ya ] && [ "$n" -ge 4 ]; } || { [ "$1" = tidak ] && [ "$n" -le 1 ]; }; then benar "$2 ($n dari 6 detik, $db dB)"; else
    salah "$2 ($n dari 6 detik, $db dB)"
    a shell dumpsys media.audio_flinger | grep -A4 "power history (resolution: 1000" | cut -c1-180 | head -12
    for S in $A $B; do
      echo "--- $S"
      a shell dumpsys audio | grep -iE "^ *session:|silenced|^- mode \(" | cut -c1-220 | tail -8
      a shell dumpsys activity services $app | grep -iE "isForeground|WhileInUse|types=" | cut -c1-200 | head -8
      a shell dumpsys media.audio_flinger | awk '/Input thread/{p=1} /Output thread/{p=0} p' | grep -A8 -E "Input thread|power history .resolution: 1000|Active|^ +Id" | cut -c1-170 | head -50
      a logcat -d | grep -iE "Konvoiku *:|APM_|silenc|AudioFlinger|ForegroundService" | grep -v "createTrack" | tail -14 | cut -c1-200
    done
  fi
}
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
  ambil_qr 03-hotspot || salah "QR hotspot terbaca"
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
  klik "Pakai router atau WiFi yang sama"; sleep 4; ambil_qr 05-qr
  kode=$(sed -E 's/&a=[^&]*//; s/$/\&a=10.0.2.2/' <<< "$kode")
  adb -s $A emu redir add udp:47770:47770
  S=$B; a shell "am start -a android.intent.action.VIEW -d '$kode'" > /dev/null; sleep 2; klik Gabung; sleep 5
  ada "tersambung" "Suara lancar" "$(tulisan)"
fi

echo "== suara dari mikrofon ke pengeras suara"
for S in $A $B; do a shell dumpsys audio | grep -iE "^- mode|Mode owner|setMode|MODE_IN_COMM|setCommunicationDevice" | cut -c1-200 | head -14; done
S=$A; bunyi ya "suara Sari keluar di HP Budi"
S=$B; bunyi ya "suara Budi keluar di HP Sari"
S=$B; klik "Bisukan mikrofon"
S=$A; bunyi tidak "HP Budi diam waktu Sari membisukan mikrofonnya"
S=$B; klik "Mikrofon mati"
S=$A; bunyi ya "suara Sari keluar lagi"
echo "== lagi dengan layar mati"
for S in $A $B; do a shell input keyevent 223; done; sleep 30
S=$A; bunyi ya "layar mati, suara Sari keluar di HP Budi"
S=$B; bunyi ya "layar mati, suara Budi keluar di HP Sari"
for S in $A $B; do a shell input keyevent 224; a shell wm dismiss-keyguard; tahan "Tahan untuk selesai" 1700; sleep 2; tulisan | grep -E "Bagus sampai|Total|putus|Jarak|Menit"; done
periksa_mati
exit $gagal
