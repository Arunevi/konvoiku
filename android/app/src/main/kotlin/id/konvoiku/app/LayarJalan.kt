package id.konvoiku.app

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.konvoiku.inti.StatusTeman
import kotlinx.coroutines.launch
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

/** Umur posisi, supaya titik lama tidak dikira posisi sekarang. */
fun umur(ms: ULong?): String = when (val d = ms?.let { (it / 1000u).toLong() }) {
    null -> "posisinya belum masuk"
    in 0..9 -> "posisi sekarang"
    in 10..59 -> "$d detik lalu"
    else -> "${d / 60} menit lalu"
}

fun meter(m: Double): String = if (m < 1000) "${m.roundToInt()} m" else "%.1f km".format(m / 1000).replace('.', ',')

@Composable
fun LayarJalan(k: Keadaan) {
    val c = LocalContext.current
    var lihatQr by remember { mutableStateOf(false) }
    val qr = k.pusat && k.kode != null && (k.teman.isEmpty() || lihatQr)
    Column(Modifier.fillMaxSize().safeDrawingPadding().padding(horizontal = 16.dp, vertical = 8.dp), Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp)) {
            AnimatedVisibility(k.masalah != null) {
                Kartu(latar = warna.latarAwas) {
                    Teks(k.masalah.orEmpty(), warnanya = warna.awas, tebal = FontWeight.SemiBold)
                    if (k.bisaUlang) {
                        Spacer(Modifier.height(10.dp))
                        Tombol(if (k.pusat) "Nyalakan lagi" else "Sambungkan lagi", utama = false, tinggi = 52.dp, ukuran = 16.sp) { Perjalanan.ulang(c) }
                    }
                }
            }
            when {
                qr -> KartuQr(k)
                k.teman.isEmpty() -> Kartu {
                    Judul(if (k.pusat) "Menyalakan hotspot" else "Menyambung ke HP pusat")
                    Teks(
                        if (k.pusat) "Kode QR muncul di sini setelah hotspotnya siap." else "Kalau Android bertanya soal WiFi, pilih Hubungkan.",
                        warnanya = warna.redup,
                    )
                }
                else -> {
                    Radar(k.teman, k.arahku, Modifier.fillMaxWidth().widthIn(max = 420.dp).aspectRatio(1f))
                    k.teman.forEach { BarisTeman(it) }
                }
            }
            if (!k.gps) Peringatan("GPS belum dapat posisi. Coba di luar ruangan.")
            if (!k.mikrofon) Peringatan("Mikrofon sedang dipakai aplikasi lain, jadi suaramu tidak terkirim.")
            if (k.suara.isNotEmpty()) Teks("Suara lewat ${k.suara}", ukuran = 14.sp, warnanya = warna.redup)
            if (k.pusat && k.kode != null && k.teman.isNotEmpty()) {
                Tombol(if (lihatQr) "Kembali ke radar" else "Tampilkan QR lagi", Modifier.fillMaxWidth(), utama = false, tinggi = 52.dp, ukuran = 16.sp) { lihatQr = !lihatQr }
            }
        }
        // Dua tombol besar saja, supaya gampang ditekan dengan sarung tangan.
        Tombol(
            if (k.bisu) "Mikrofon mati, ketuk untuk bicara" else "Bisukan mikrofon",
            Modifier.fillMaxWidth(), tinggi = 92.dp, ukuran = 22.sp,
            latar = if (k.bisu) warna.latarAwas else warna.utama, warnaIsi = if (k.bisu) warna.awas else warna.diUtama,
        ) { Perjalanan.bisu(c) }
        TahanSelesai { Perjalanan.selesai(c) }
    }
}

@Composable
private fun Peringatan(isi: String) = Teks(isi, ukuran = 15.sp, warnanya = warna.awas, tebal = FontWeight.SemiBold)

@Composable
private fun KartuQr(k: Keadaan) = Kartu {
    val kode = k.kode ?: return@Kartu
    val gambar = remember(kode) { gambarQr(kode).asImageBitmap() }
    Judul("Teman memindai ini", Modifier.fillMaxWidth())
    Spacer(Modifier.height(4.dp))
    Teks(
        if (k.satuWifi) "HP teman harus sudah di WiFi yang sama, lalu pilih Gabung lewat QR." else "Di HP teman, buka Konvoiku lalu pilih Gabung lewat QR.",
        ukuran = 15.sp, warnanya = warna.redup,
    )
    Spacer(Modifier.height(14.dp))
    Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Color.White).padding(6.dp), Alignment.Center) {
        Image(gambar, "Kode QR rombongan", Modifier.widthIn(max = 340.dp).fillMaxWidth().aspectRatio(1f), filterQuality = FilterQuality.None)
    }
}

@Composable
private fun BarisTeman(t: StatusTeman) = Kartu(dalam = androidx.compose.foundation.layout.PaddingValues(16.dp)) {
    val lancar = t.tersambung && t.hilangPersen < 5u
    val cat by androidx.compose.animation.animateColorAsState(
        if (!t.tersambung) warna.bahaya else if (lancar) warna.utama else warna.awas, label = "status",
    )
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Teks(t.nama, ukuran = 20.sp, tebal = FontWeight.Bold, baris = 1)
            Teks(
                when {
                    !t.tersambung -> "Suara terputus"
                    t.bisu -> "Mikrofonnya mati"
                    lancar -> "Suara lancar"
                    else -> "Suara putus-putus"
                },
                warnanya = cat, tebal = FontWeight.SemiBold,
            )
        }
        Column(horizontalAlignment = Alignment.End) {
            Teks(t.jarakM?.let(::meter) ?: "?", ukuran = 26.sp, tebal = FontWeight.ExtraBold)
            Teks(umur(t.umurPosisiMs), ukuran = 14.sp, warnanya = if ((t.umurPosisiMs ?: ULong.MAX_VALUE) < 10_000u) warna.redup else warna.awas)
        }
    }
    Spacer(Modifier.height(10.dp))
    Meteran(t.keras.toInt() / 100f)
    Spacer(Modifier.height(10.dp))
    val rinci = buildList {
        if (t.tersambung) {
            add("hilang ${t.hilangPersen}%")
            t.didengarPersen?.let { add("dia dengar kamu $it%") }
            // Jalan satu arah, ditambah yang sedang ditahan supaya suaranya rata.
            t.rttMs?.let { add("jeda sekitar ${it / 2u + t.penyanggaMs + 40u} ms") }
        }
        t.baterai?.let { add("baterai $it%") }
    }
    Teks(rinci.joinToString(", ").replaceFirstChar { it.uppercase() }, ukuran = 14.sp, warnanya = warna.redup)
}

@Composable
private fun Meteran(isi: Float) {
    val n by animateFloatAsState(isi.coerceIn(0f, 1f), tween(160), label = "keras")
    Box(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)).background(warna.garis)
            .semantics { contentDescription = "Keras suara ${(isi * 100).roundToInt()}" },
    ) {
        Box(Modifier.fillMaxWidth(n).fillMaxHeight().background(warna.utama))
    }
}

private val SKALA = listOf(25, 50, 100, 200, 400, 800, 1600, 3200, 6400, 12800, 25600)

/** Teman di sekelilingku. Kalau sedang bergerak, atas berarti depan. Kalau diam, atas berarti utara. */
@Composable
fun Radar(teman: List<StatusTeman>, arahku: Float?, modifier: Modifier = Modifier) {
    val w = warna
    val ukur = rememberTextMeasurer()
    val jauh = teman.maxOfOrNull { it.jarakM ?: 0.0 } ?: 0.0
    val batas = SKALA.firstOrNull { jauh <= it } ?: SKALA.last()
    val skala by animateFloatAsState(batas.toFloat(), tween(500), label = "skala")
    val ket = teman.joinToString { "${it.nama} ${it.jarakM?.let(::meter) ?: "belum diketahui"}" }
    Canvas(modifier.semantics { contentDescription = "Radar: $ket" }) {
        val r = min(size.width, size.height) / 2 * 0.86f
        val pusat = center
        val kecil = TextStyle(w.redup, 12.sp, FontWeight.Medium)
        drawCircle(w.kartu, r, pusat)
        for (i in 1..2) {
            drawCircle(w.garis, r * i / 2, pusat, style = Stroke(1.5.dp.toPx()))
            val t = ukur.measure(meter(skala * i / 2.0), kecil)
            drawText(t, topLeft = Offset(pusat.x - t.size.width / 2, pusat.y + r * i / 2 - t.size.height - 3.dp.toPx()))
        }
        val atas = ukur.measure(if (arahku != null) "Depan" else "Utara", kecil.copy(fontWeight = FontWeight.Bold))
        drawText(atas, topLeft = Offset(pusat.x - atas.size.width / 2, pusat.y - r + 5.dp.toPx()))
        // Aku, sebagai panah kecil.
        val s = 11.dp.toPx()
        drawPath(
            Path().apply {
                moveTo(pusat.x, pusat.y - s * 1.2f); lineTo(pusat.x + s, pusat.y + s); lineTo(pusat.x, pusat.y + s * 0.5f); lineTo(pusat.x - s, pusat.y + s); close()
            },
            w.tulisan,
        )
        for (t in teman) {
            val jarak = t.jarakM ?: continue
            val sudut = Math.toRadians((t.arah ?: 0.0) - (arahku ?: 0f))
            val d = (jarak / skala).coerceAtMost(1.0) * r
            val di = Offset(pusat.x + (sin(sudut) * d).toFloat(), pusat.y - (cos(sudut) * d).toFloat())
            val ms = (t.umurPosisiMs ?: ULong.MAX_VALUE)
            val warnaTitik = if (ms < 10_000u) w.utama else if (ms < 60_000u) w.utama.copy(alpha = 0.45f) else w.redup
            if (t.keras > 20u) drawCircle(w.utama.copy(alpha = 0.18f), 12.dp.toPx() + t.keras.toInt() / 100f * 14.dp.toPx(), di)
            drawCircle(w.kartu, 13.dp.toPx(), di)
            drawCircle(warnaTitik, 10.dp.toPx(), di)
            val n = ukur.measure(t.nama, TextStyle(w.tulisan, 14.sp, FontWeight.Bold))
            val x = (di.x - n.size.width / 2).coerceIn(0f, size.width - n.size.width)
            drawText(n, topLeft = Offset(x, if (di.y > pusat.y + r * 0.7f) di.y - 15.dp.toPx() - n.size.height else di.y + 14.dp.toPx()))
        }
    }
}

/** Selesai harus ditahan, supaya tidak tertekan di dalam saku. */
@Composable
private fun TahanSelesai(selesai: () -> Unit) {
    val isi = remember { Animatable(0f) }
    val lingkup = rememberCoroutineScope()
    val w = warna
    Box(
        Modifier.fillMaxWidth().height(60.dp).clip(RoundedCornerShape(20.dp)).background(w.kartu)
            .semantics { onClick("Selesaikan perjalanan") { selesai(); true } }
            .pointerInput(Unit) {
                detectTapGestures(onPress = {
                    val jalan = lingkup.launch {
                        isi.animateTo(1f, tween(1_200, easing = LinearEasing))
                        selesai()
                    }
                    tryAwaitRelease()
                    if (isi.value < 1f) {
                        jalan.cancel()
                        lingkup.launch { isi.animateTo(0f, tween(200)) }
                    }
                })
            },
        Alignment.Center,
    ) {
        Canvas(Modifier.fillMaxSize()) { drawRect(w.bahaya.copy(alpha = 0.28f), size = size.copy(width = size.width * isi.value)) }
        Teks("Tahan untuk selesai", tebal = FontWeight.Bold, warnanya = w.bahaya, ukuran = 17.sp, rata = TextAlign.Center)
    }
}
