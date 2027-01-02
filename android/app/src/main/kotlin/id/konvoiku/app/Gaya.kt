package id.konvoiku.app

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

class Warna(
    val latar: Color, val kartu: Color, val garis: Color, val tulisan: Color, val redup: Color,
    val utama: Color, val diUtama: Color, val lembut: Color, val awas: Color, val latarAwas: Color, val bahaya: Color,
)

private val TERANG = Warna(
    latar = Color(0xFFF4F6F3), kartu = Color.White, garis = Color(0xFFDDE3DD), tulisan = Color(0xFF12201A), redup = Color(0xFF55645C),
    utama = Color(0xFF0B6B4F), diUtama = Color.White, lembut = Color(0xFFDDF1E8), awas = Color(0xFF8A4B00), latarAwas = Color(0xFFFFEBCB),
    bahaya = Color(0xFFB3261E),
)
private val GELAP = Warna(
    latar = Color(0xFF0D1210), kartu = Color(0xFF18201C), garis = Color(0xFF2B3631), tulisan = Color(0xFFEAF2ED), redup = Color(0xFF9DB0A6),
    utama = Color(0xFF4CD6A3), diUtama = Color(0xFF00291C), lembut = Color(0xFF173B2E), awas = Color(0xFFFFC46B), latarAwas = Color(0xFF3A2A10),
    bahaya = Color(0xFFFF8A80),
)

private val LokalWarna = staticCompositionLocalOf { TERANG }
val warna: Warna @Composable get() = LokalWarna.current

@Composable
fun Tema(isi: @Composable () -> Unit) = CompositionLocalProvider(LokalWarna provides if (isSystemInDarkTheme()) GELAP else TERANG, content = isi)

@Composable
fun Teks(
    isi: String, modifier: Modifier = Modifier, ukuran: TextUnit = 16.sp, tebal: FontWeight = FontWeight.Normal,
    warnanya: Color = warna.tulisan, rata: TextAlign = TextAlign.Start, baris: Int = Int.MAX_VALUE,
) = BasicText(
    isi, modifier, TextStyle(warnanya, ukuran, tebal, textAlign = rata, lineHeight = ukuran * 1.35f),
    overflow = TextOverflow.Ellipsis, maxLines = baris,
)

@Composable
fun Judul(isi: String, modifier: Modifier = Modifier) = Teks(isi, modifier, 20.sp, FontWeight.Bold)

@Composable
fun Kartu(
    modifier: Modifier = Modifier, latar: Color = warna.kartu, dalam: PaddingValues = PaddingValues(18.dp), isi: @Composable ColumnScope.() -> Unit,
) = Column(modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(latar).padding(dalam), content = isi)

@Composable
fun Tombol(
    isi: String, modifier: Modifier = Modifier, utama: Boolean = true, aktif: Boolean = true, tinggi: Dp = 60.dp,
    latar: Color = if (utama) warna.utama else warna.lembut, warnaIsi: Color = if (utama) warna.diUtama else warna.utama, ukuran: TextUnit = 18.sp,
    klik: () -> Unit,
) {
    val sumber = remember { MutableInteractionSource() }
    val ditekan by sumber.collectIsPressedAsState()
    val skala by animateFloatAsState(if (ditekan) 0.97f else 1f, label = "tekan")
    val w by animateColorAsState(if (aktif) latar else warna.garis, label = "latar")
    Box(
        modifier.graphicsLayer { scaleX = skala; scaleY = skala }.heightIn(min = tinggi).clip(RoundedCornerShape(20.dp)).background(w)
            .clickable(sumber, null, enabled = aktif, role = Role.Button, onClick = klik).padding(horizontal = 18.dp, vertical = 10.dp),
        Alignment.Center,
    ) { Teks(isi, ukuran = ukuran, tebal = FontWeight.Bold, warnanya = if (aktif) warnaIsi else warna.redup, rata = TextAlign.Center) }
}

@Composable
fun Keping(isi: String, dipilih: Boolean, modifier: Modifier = Modifier, klik: () -> Unit) {
    val latar by animateColorAsState(if (dipilih) warna.utama else warna.lembut, label = "keping")
    Box(
        modifier.heightIn(min = 48.dp).clip(RoundedCornerShape(16.dp)).background(latar).clickable(role = Role.RadioButton, onClick = klik)
            .padding(horizontal = 14.dp),
        Alignment.Center,
    ) { Teks(isi, ukuran = 15.sp, tebal = FontWeight.SemiBold, warnanya = if (dipilih) warna.diUtama else warna.utama) }
}
