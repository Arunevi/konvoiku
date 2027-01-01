package id.konvoiku.app

import android.content.Intent
import android.media.AudioManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle

/** Layar yang sedang dibuka. Layar perjalanan tidak ada di sini, karena selalu menang selama perjalanan berjalan. */
sealed interface Layar {
    data object Mulai : Layar
    data object Pindai : Layar
    data class Yakin(val kode: String) : Layar
    data class Hasil(val berkas: String) : Layar
}

class MainActivity : ComponentActivity() {
    private var layar by mutableStateOf<Layar>(Layar.Mulai)

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        volumeControlStream = AudioManager.STREAM_VOICE_CALL
        if (savedInstanceState == null) buka(intent)
        setContent { Tema { Aplikasi(layar) { layar = it } } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        buka(intent)
    }

    private fun buka(i: Intent) {
        if (i.action == Intent.ACTION_VIEW) i.dataString?.let { layar = Layar.Yakin(it) }
    }
}

@Composable
private fun Aplikasi(layar: Layar, ke: (Layar) -> Unit) {
    val c = LocalContext.current
    val keadaan by Perjalanan.keadaan.collectAsStateWithLifecycle()
    LaunchedEffect(keadaan.selesai) {
        keadaan.selesai?.let {
            ke(Layar.Hasil(it))
            Perjalanan.hasilDibuka()
        }
    }
    // Kode yang sudah dipakai tidak ditanyakan lagi setelah perjalanannya selesai.
    LaunchedEffect(keadaan.jalan) { if (keadaan.jalan) ke(Layar.Mulai) }
    BackHandler(!keadaan.jalan && layar != Layar.Mulai) { ke(Layar.Mulai) }
    Box(Modifier.fillMaxSize().background(warna.latar)) {
        AnimatedContent(
            if (keadaan.jalan) null else layar,
            transitionSpec = { (fadeIn(tween(220)) + scaleIn(tween(220), 0.97f)) togetherWith fadeOut(tween(120)) },
            label = "layar",
        ) { l ->
            when (l) {
                null -> LayarJalan(keadaan)
                Layar.Mulai -> LayarMulai(
                    masalah = keadaan.masalah,
                    buat = { Perjalanan.buat(c, it) },
                    gabung = { ke(Layar.Pindai) },
                    hasil = { ke(Layar.Hasil(it)) },
                )
                Layar.Pindai -> LayarPindai(ketemu = { ke(Layar.Yakin(it)) }, kembali = { ke(Layar.Mulai) })
                is Layar.Yakin -> LayarYakin(l.kode, gabung = { Perjalanan.gabung(c, l.kode) }, kembali = { ke(Layar.Mulai) })
                is Layar.Hasil -> LayarHasil(l.berkas, kembali = { ke(Layar.Mulai) })
            }
        }
    }
}
