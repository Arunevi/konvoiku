package id.konvoiku.app

import android.content.Context
import java.io.File
import java.security.SecureRandom

/** Yang diingat di HP ini saja: nama, tanda HP, letak HP, dan catatan perjalanan. */
class Simpanan(context: Context) {
    private val app = context.applicationContext
    private val p = app.getSharedPreferences("konvoiku", Context.MODE_PRIVATE)

    var nama: String
        get() = p.getString("nama", "")!!
        set(v) = p.edit().putString("nama", v.trim().take(20)).apply()

    var letak: String
        get() = p.getString("letak", LETAK.first())!!
        set(v) = p.edit().putString("letak", v).apply()

    /** Acak dan hanya dipakai untuk mengenali HP yang sama dalam satu rombongan. */
    val anggota: ULong
        get() {
            val lama = p.getLong("anggota", 0)
            if (lama != 0L) return lama.toULong()
            val baru = SecureRandom().nextLong()
            p.edit().putLong("anggota", baru).apply()
            return baru.toULong()
        }

    private val folder get() = File(app.filesDir, "catatan").apply { mkdirs() }

    fun catatanBaru() = File(folder, "${System.currentTimeMillis()}.txt")

    /** Yang terbaru di depan. */
    fun catatan(): List<File> = folder.listFiles().orEmpty().filter { it.name.endsWith(".txt") }.sortedByDescending { it.name }

    companion object {
        val LETAK = listOf("Di saku", "Di tas", "Di setang", "Di tangan")
    }
}
