package id.konvoiku.app

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.ToneGenerator
import android.speech.tts.TextToSpeech
import java.util.Locale

/** Pemberitahuan lewat suara, supaya tidak perlu melihat layar. Kalau HP tidak punya suara Indonesia, gantinya bunyi bip. */
class Ucap(context: Context) {
    private var bisa = false
    private val nada = runCatching { ToneGenerator(AudioManager.STREAM_VOICE_CALL, 70) }.getOrNull()
    private val tts: TextToSpeech = TextToSpeech(context.applicationContext) { siap(it) }

    private fun siap(hasil: Int) {
        if (hasil != TextToSpeech.SUCCESS) return
        bisa = tts.setLanguage(Locale.forLanguageTag("id-ID")) >= TextToSpeech.LANG_AVAILABLE
        tts.setAudioAttributes(
            AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build(),
        )
    }

    fun katakan(teks: String, baik: Boolean) {
        nada?.startTone(if (baik) ToneGenerator.TONE_PROP_ACK else ToneGenerator.TONE_PROP_NACK, 250)
        if (bisa) tts.speak(teks, TextToSpeech.QUEUE_ADD, null, teks)
    }

    fun tutup() {
        tts.shutdown()
        nada?.release()
    }
}
