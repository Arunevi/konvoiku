package id.konvoiku.app

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import id.konvoiku.inti.Baris
import id.konvoiku.inti.Hasil
import id.konvoiku.inti.HasilTeman
import id.konvoiku.inti.bacaHasil
import id.konvoiku.inti.csvHasil
import id.konvoiku.inti.teksHasil
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Hanya ringkasan dan tabel jarak yang keluar dari aplikasi, tanpa koordinat. */
private fun bagikan(c: Context, h: Hasil, berkas: String) = runCatching {
    val nama = "konvoiku-" + SimpleDateFormat("yyyyMMdd-HHmm", Locale.US).format(Date(h.mulaiMs.toLong()))
    val folder = File(c.cacheDir, "hasil").apply { deleteRecursively(); mkdirs() }
    val teks = teksHasil(h)
    val semua = listOf(File(folder, "$nama.txt").apply { writeText(teks) }, File(folder, "$nama.csv").apply { writeText(csvHasil(berkas)) })
    val alamat = ArrayList(semua.map { FileProvider.getUriForFile(c, c.packageName + ".berkas", it) })
    val kirim = Intent(Intent.ACTION_SEND_MULTIPLE).setType("text/*").putExtra(Intent.EXTRA_TEXT, teks)
        .putParcelableArrayListExtra(Intent.EXTRA_STREAM, alamat).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    c.startActivity(Intent.createChooser(kirim, "Bagikan hasil tes"))
}.onFailure { catat("bagikan", it) }

private fun koma(v: Double) = "%.1f".format(Locale.US, v).replace('.', ',').removeSuffix(",0")

@Composable
fun LayarHasil(berkas: String, kembali: () -> Unit) {
    val c = LocalContext.current
    val h = remember(berkas) { bacaHasil(berkas) }
    Column(Modifier.fillMaxSize().safeDrawingPadding().padding(horizontal = 18.dp, vertical = 10.dp), Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), Arrangement.spacedBy(14.dp)) {
            if (h == null) {
                Judul("Catatannya tidak bisa dibaca")
            } else {
                Column {
                    Teks("Hasil tes", ukuran = 30.sp, tebal = FontWeight.ExtraBold)
                    Teks("${tanggal(h.mulaiMs.toLong())}, ${lama(h.lamaDetik.toInt())}", warnanya = warna.redup)
                    Teks(h.keterangan, ukuran = 14.sp, warnanya = warna.redup)
                }
                if (!h.selesaiWajar || h.bekuKali > 0u) {
                    Kartu(latar = warna.latarAwas) {
                        if (!h.selesaiWajar) Teks("Aplikasinya berhenti sendiri sebelum kamu menekan selesai.", warnanya = warna.awas, tebal = FontWeight.SemiBold)
                        if (h.bekuKali > 0u) {
                            Teks("HP sempat membekukan aplikasi ${h.bekuKali} kali, total ${lama(h.bekuDetik.toInt())}.", warnanya = warna.awas, tebal = FontWeight.SemiBold)
                        }
                    }
                }
                if (h.teman.isEmpty()) Kartu { Teks("Belum ada teman yang tersambung di tes ini.") }
                h.teman.forEach { KartuTeman(it) }
                Kartu {
                    Teks("Layar mati ${lama(h.layarMatiDetik.toInt())} dari ${lama(h.lamaDetik.toInt())}", ukuran = 15.sp)
                    h.kejadian.forEach { Teks("Menit $it", ukuran = 14.sp, warnanya = warna.redup) }
                }
            }
        }
        if (h != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Tombol("Bagikan", Modifier.weight(1f)) { bagikan(c, h, berkas) }
                Tombol("Salin", Modifier.weight(1f), utama = false) {
                    c.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Hasil tes Konvoiku", teksHasil(h)))
                }
            }
        }
        Tombol("Kembali", Modifier.fillMaxWidth(), utama = false, klik = kembali)
    }
}

@Composable
private fun KartuTeman(t: HasilTeman) = Kartu {
    Teks("Suara dari ${t.nama}", warnanya = warna.redup, tebal = FontWeight.SemiBold)
    val bagus = t.jarakBagusM
    Teks(
        when {
            t.baris.isEmpty() -> "Jaraknya tidak diketahui"
            bagus == null -> "Putus-putus sejak dekat"
            else -> "Bagus sampai $bagus m"
        },
        ukuran = 26.sp, tebal = FontWeight.ExtraBold,
    )
    Teks(
        t.jarakTerjauhM?.let { "Terjauh yang masih tersambung $it m. " }.orEmpty() + "Total ${koma(t.hilangPersen)}% suara hilang.",
        ukuran = 15.sp, warnanya = warna.redup,
    )
    Spacer(Modifier.height(14.dp))
    t.baris.forEach { BarisJarak(it) }
    if (t.baris.isNotEmpty()) Teks("Batang penuh berarti semua suara sampai. Detik putus dihitung sebagai hilang.", ukuran = 13.sp, warnanya = warna.redup)
    if (t.putus.isNotEmpty()) {
        Spacer(Modifier.height(14.dp))
        Teks("Putus ${t.putus.size} kali", tebal = FontWeight.Bold)
        t.putus.take(8).forEach { p ->
            val di = p.jarakPutusM?.let { "Di $it m" } ?: "Jarak tidak diketahui"
            val lagi = if (!p.tersambungLagi) "tidak tersambung lagi" else p.jarakSambungM?.let { "tersambung lagi di $it m" } ?: "tersambung lagi"
            Teks("$di, ${lama(p.lamaDetik.toInt())}, $lagi", ukuran = 15.sp, warnanya = warna.redup)
        }
    }
    if (t.putusDetik > 0u) {
        Teks("Selama putus, ${lama(t.putusBersinyalDetik.toInt())} dari ${lama(t.putusDetik.toInt())} ada sinyal seluler.", ukuran = 15.sp, warnanya = warna.redup)
    }
    if (t.tanpaJarakDetik > 0u) Teks("${lama(t.tanpaJarakDetik.toInt())} tanpa jarak karena GPS kosong.", ukuran = 15.sp, warnanya = warna.redup)
}

@Composable
private fun BarisJarak(b: Baris) {
    val sampai = (b.detik - b.putusDetik).toFloat() / b.detik.toFloat() * (1f - b.hilangPersen.toFloat() / 100f)
    Row(Modifier.fillMaxWidth().padding(bottom = 10.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        Teks(b.sampaiM?.let { "${b.dariM}-$it m" } ?: "${b.dariM}+ m", Modifier.width(84.dp), 15.sp, FontWeight.SemiBold)
        Box(Modifier.weight(1f).height(18.dp).clip(RoundedCornerShape(6.dp)).background(warna.garis)) {
            Box(Modifier.fillMaxWidth(sampai.coerceIn(0f, 1f)).fillMaxHeight().background(if (b.bagus) warna.utama else warna.awas))
        }
        Column(Modifier.width(96.dp), horizontalAlignment = Alignment.End) {
            Teks("${koma(sampai * 100.0)}%", ukuran = 15.sp, tebal = FontWeight.Bold, rata = TextAlign.End)
            Teks(lama(b.detik.toInt()).replace(" menit", "m").replace(" detik", "d") + (b.rttMs?.let { ", $it ms" } ?: ""), ukuran = 12.sp, warnanya = warna.redup, rata = TextAlign.End)
        }
    }
}
