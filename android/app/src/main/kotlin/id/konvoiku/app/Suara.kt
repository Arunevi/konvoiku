package id.konvoiku.app

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.NoiseSuppressor
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.os.SystemClock
import kotlin.concurrent.thread

private const val LAJU = 16_000
private const val BITA = 640 // 20 milidetik

/** Mikrofon dan pengeras suara, lewat headset kalau ada. */
class Suara(
    context: Context,
    private val kirim: (ByteArray) -> Unit,
    private val ambil: () -> ByteArray,
    private val lewat: (nama: String) -> Unit,
    private val kabar: (String) -> Unit,
) {
    private val audio = context.applicationContext.getSystemService(AudioManager::class.java)
    private val utama = Handler(Looper.getMainLooper())
    @Volatile private var jalan = false
    private val utas = mutableListOf<Thread>()

    /** Mikrofon benar-benar memberi suara, tidak dipakai atau dibungkam aplikasi lain. */
    @Volatile var mikrofonHidup = false
        private set

    private val sifat = AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
        .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
        .build()
    private val fokus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK).setAudioAttributes(sifat).build()

    private val alat = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(a: Array<AudioDeviceInfo>) = pilihAlat()
        override fun onAudioDevicesRemoved(a: Array<AudioDeviceInfo>) = pilihAlat()
    }

    fun mulai() {
        jalan = true
        audio.mode = AudioManager.MODE_IN_COMMUNICATION
        audio.requestAudioFocus(fokus)
        audio.registerAudioDeviceCallback(alat, utama)
        pilihAlat()
        utas += thread(name = "mikrofon") { rekam() }
        utas += thread(name = "pengeras") { putar() }
    }

    fun berhenti() {
        jalan = false
        utas.forEach { it.join(1_000) }
        audio.unregisterAudioDeviceCallback(alat)
        if (Build.VERSION.SDK_INT >= 31) audio.clearCommunicationDevice()
        audio.abandonAudioFocusRequest(fokus)
        audio.mode = AudioManager.MODE_NORMAL
    }

    @Suppress("DEPRECATION")
    private fun pilihAlat() {
        if (!jalan) return
        runCatching {
            if (Build.VERSION.SDK_INT >= 31) {
                val ada = audio.availableCommunicationDevices
                val d = URUTAN.firstNotNullOfOrNull { j -> ada.firstOrNull { it.type == j } } ?: return
                if (audio.communicationDevice?.id != d.id) audio.setCommunicationDevice(d)
                lewat(if (d.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER) SPEAKER else "headset ${d.productName}".trim())
            } else {
                val ada = audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
                val d = URUTAN.firstNotNullOfOrNull { j -> ada.firstOrNull { it.type == j } } ?: return
                val biru = d.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO
                if (biru) audio.startBluetoothSco() else audio.stopBluetoothSco()
                audio.isBluetoothScoOn = biru
                audio.isSpeakerphoneOn = d.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER
                lewat(if (d.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER) SPEAKER else "headset ${d.productName}".trim())
            }
        }.onFailure { catat("pilih alat suara", it) }
    }

    @SuppressLint("MissingPermission")
    private fun rekam() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        val wadah = ByteArray(BITA)
        while (jalan) {
            val r = runCatching {
                val paling = AudioRecord.getMinBufferSize(LAJU, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
                AudioRecord(
                    MediaRecorder.AudioSource.VOICE_COMMUNICATION, LAJU, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT,
                    maxOf(paling, BITA * 4),
                ).also { it.startRecording() }
            }.onFailure { catat("mikrofon", it) }.getOrNull()
            if (r != null && r.recordingState == AudioRecord.RECORDSTATE_RECORDING) {
                val olah = listOfNotNull(
                    if (AcousticEchoCanceler.isAvailable()) AcousticEchoCanceler.create(r.audioSessionId)?.apply { enabled = true } else null,
                    if (NoiseSuppressor.isAvailable()) NoiseSuppressor.create(r.audioSessionId)?.apply { enabled = true } else null,
                )
                var putaran = 0
                while (jalan) {
                    var n = 0
                    while (n < BITA) {
                        val k = r.read(wadah, n, BITA - n)
                        if (k <= 0) break
                        n += k
                    }
                    if (n < BITA) break
                    // Saat aplikasi lain atau Android membungkam mikrofon, isinya nol tanpa kesalahan apa pun. Diperiksa tiap detik.
                    if (putaran++ % 50 == 0) {
                        val hidup = r.activeRecordingConfiguration?.isClientSilenced != true
                        if (hidup != mikrofonHidup && putaran > 1) kabar(if (hidup) "Mikrofon bisa dipakai lagi" else "Mikrofon dibungkam Android")
                        mikrofonHidup = hidup
                    }
                    kirim(wadah)
                }
                olah.forEach { it.release() }
                runCatching { r.stop() }
            }
            r?.release()
            mikrofonHidup = false
            // Mikrofon sedang dipakai aplikasi lain. Keheningan tetap dikirim, supaya catatan ukurnya tidak salah mengira putus.
            val mulai = SystemClock.elapsedRealtime()
            val diam = ByteArray(BITA)
            for (i in 1..50) {
                if (!jalan) break
                kirim(diam)
                SystemClock.sleep((mulai + i * 20 - SystemClock.elapsedRealtime()).coerceAtLeast(0))
            }
        }
    }

    private fun putar() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        while (jalan) {
            val t = runCatching {
                val paling = AudioTrack.getMinBufferSize(LAJU, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT)
                AudioTrack.Builder()
                    .setAudioAttributes(sifat)
                    .setAudioFormat(
                        AudioFormat.Builder().setSampleRate(LAJU).setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                            .setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build(),
                    )
                    .setTransferMode(AudioTrack.MODE_STREAM)
                    .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
                    .setBufferSizeInBytes(maxOf(paling, BITA * 3))
                    .build().also { it.play() }
            }.onFailure { catat("pengeras", it) }.getOrNull()
            while (t != null && jalan) {
                if (t.write(ambil(), 0, BITA) < BITA) break
            }
            t?.release()
            if (jalan) SystemClock.sleep(300)
        }
    }

    private companion object {
        const val SPEAKER = "pengeras suara HP"
        val URUTAN = buildList {
            if (Build.VERSION.SDK_INT >= 31) add(AudioDeviceInfo.TYPE_BLE_HEADSET)
            add(AudioDeviceInfo.TYPE_BLUETOOTH_SCO)
            add(AudioDeviceInfo.TYPE_WIRED_HEADSET)
            add(AudioDeviceInfo.TYPE_USB_HEADSET)
            add(AudioDeviceInfo.TYPE_WIRED_HEADPHONES)
            add(AudioDeviceInfo.TYPE_BUILTIN_SPEAKER)
        }
    }
}
