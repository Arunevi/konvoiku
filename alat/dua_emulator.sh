#!/usr/bin/env bash
# Menyalakan dua emulator di GitHub Actions, masing-masing dengan mikrofon dan pengeras suara buatan sendiri.
# A jadi HP pusat (Android 16), B jadi HP teman (Android 15).
set -eo pipefail
sudo chmod 666 /dev/kvm
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
echo "$PATH" | tr ':' '\n' | grep "$ANDROID_HOME" >> "$GITHUB_PATH"
sudo apt-get update -qq
sudo apt-get install -y -qq pulseaudio pulseaudio-utils espeak-ng ffmpeg > /dev/null
python3 -m pip install --quiet pillow opencv-python-headless numpy pystoi
pulseaudio --start --exit-idle-time=-1
for p in A B; do
  pactl load-module module-null-sink sink_name=mik$p > /dev/null
  pactl load-module module-null-sink sink_name=dengar$p > /dev/null
done
export ANDROID_AVD_HOME="$HOME/.android/avd"
mkdir -p "$ANDROID_AVD_HOME"
gambarA="system-images;android-36;google_apis;x86_64" gambarB="system-images;android-35;google_apis;x86_64"
(yes || true) | sdkmanager --install emulator "$gambarA" "$gambarB" > /dev/null
nyala() {
  echo no | avdmanager create avd -n "uji$1" -k "$2" -d pixel_6 > /dev/null
  QEMU_AUDIO_DRV=pa PULSE_SOURCE=mik$1.monitor PULSE_SINK=dengar$1 nohup emulator -avd "uji$1" -port "$3" -no-window -audio pa -allow-host-audio -no-boot-anim \
    -no-snapshot -no-metrics -gpu swiftshader_indirect -memory 3072 -cores 2 > "emulator$1.log" 2>&1 < /dev/null &
}
nyala A "$gambarA" 5554
nyala B "$gambarB" 5556
for s in emulator-5554 emulator-5556; do
  siap=
  for i in $(seq 100); do
    [ "$(timeout 5 adb -s $s shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && { siap=1; echo "$s menyala setelah $((i * 3)) detik lagi"; break; }
    sleep 3
  done
  [ -n "$siap" ] || { tail -30 emulator*.log; adb devices; exit 1; }
done
grep -iE "audio|pulse|wifi|netsim" emulatorA.log | head -12 || true
pactl list short clients || true
