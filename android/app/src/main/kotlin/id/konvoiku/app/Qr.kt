package id.konvoiku.app

import android.graphics.Bitmap
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.EncodeHintType
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.GlobalHistogramBinarizer
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel

fun gambarQr(isi: String): Bitmap {
    // Ditampilkan di layar yang bersih, jadi lebih baik kotaknya besar daripada banyak cadangan.
    val atur = mapOf(EncodeHintType.MARGIN to 2, EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.L)
    val m = QRCodeWriter().encode(isi, BarcodeFormat.QR_CODE, 0, 0, atur)
    val titik = IntArray(m.width * m.height) { if (m[it % m.width, it / m.width]) 0xFF000000.toInt() else 0xFFFFFFFF.toInt() }
    return Bitmap.createBitmap(titik, m.width, m.height, Bitmap.Config.ARGB_8888)
}

/** Mencari kode QR di satu gambar kamera (bagian terangnya saja). */
fun bacaQr(terang: ByteArray, lebarBaris: Int, lebar: Int, tinggi: Int): String? {
    val sumber = PlanarYUVLuminanceSource(terang, lebarBaris, tinggi, 0, 0, lebar, tinggi, false)
    // Cara pertama kuat untuk bayangan, cara kedua kuat untuk gambar gelap dan berbintik.
    return sequenceOf(HybridBinarizer(sumber), GlobalHistogramBinarizer(sumber)).firstNotNullOfOrNull { b ->
        runCatching { QRCodeReader().decode(BinaryBitmap(b), mapOf(DecodeHintType.TRY_HARDER to true)).text }.getOrNull()
    }
}
