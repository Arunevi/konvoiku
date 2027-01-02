package id.konvoiku.app

import android.annotation.SuppressLint
import android.content.Context
import android.net.wifi.SoftApConfiguration
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.SparseIntArray
import java.net.Inet4Address
import java.net.NetworkInterface

/**
 * Hotspot khusus lokal, dinyalakan aplikasi sendiri tanpa membuka pengaturan dan tanpa membagi kuota.
 *
 * Nama dan sandinya dibuat Android, dan selalu baru tiap kali dinyalakan. Jadi kalau hotspotnya mati, teman harus
 * memindai kode QR yang baru.
 */
class Hotspot(context: Context, private val siap: (nama: String, sandi: String) -> Unit, private val mati: (alasan: String) -> Unit) {
    private val wifi = context.applicationContext.getSystemService(WifiManager::class.java)
    private val utama = Handler(Looper.getMainLooper())
    private var pegangan: WifiManager.LocalOnlyHotspotReservation? = null
    private var ditutup = false

    fun nyalakan() {
        ditutup = false
        // 2,4 GHz lebih jauh jangkauannya. Sebelum Android 16 pilihan ini tidak ada, jadi ikut bawaan HP.
        if (Build.VERSION.SDK_INT >= 36 && coba { nyalakan24() }) return
        if (!coba { wifi.startLocalOnlyHotspot(Panggilan(false), utama) }) mati("Hotspot ditolak HP ini")
    }

    @SuppressLint("NewApi", "MissingPermission")
    private fun nyalakan24() {
        val saluran = SparseIntArray().apply { put(SoftApConfiguration.BAND_2GHZ, 0) }
        val atur = SoftApConfiguration.Builder().setChannels(saluran).build()
        wifi.startLocalOnlyHotspotWithConfiguration(atur, { utama.post(it) }, Panggilan(true))
    }

    private fun coba(f: () -> Unit) = runCatching(f).onFailure { catat("hotspot", it) }.isSuccess

    fun tutup() {
        ditutup = true
        pegangan?.close()
        pegangan = null
    }

    private inner class Panggilan(val bisaCaraBiasa: Boolean) : WifiManager.LocalOnlyHotspotCallback() {
        override fun onStarted(r: WifiManager.LocalOnlyHotspotReservation) {
            if (ditutup) return r.close()
            pegangan = r
            val (nama, sandi) = identitas(r)
            if (nama == null || sandi == null) mati("HP ini tidak memberi tahu nama hotspotnya") else siap(nama, sandi)
        }

        override fun onStopped() {
            pegangan = null
            if (!ditutup) mati("Hotspot dimatikan HP")
        }

        override fun onFailed(reason: Int) {
            if (ditutup) return
            if (bisaCaraBiasa && coba { wifi.startLocalOnlyHotspot(Panggilan(false), utama) }) return
            mati(
                when (reason) {
                    ERROR_NO_CHANNEL -> "Tidak ada saluran WiFi yang kosong"
                    ERROR_INCOMPATIBLE_MODE -> "Matikan dulu hotspot biasa di pengaturan HP, lalu coba lagi"
                    ERROR_TETHERING_DISALLOWED -> "Hotspot dilarang di HP ini"
                    else -> "Hotspot gagal menyala. Pastikan WiFi dan Lokasi HP menyala"
                },
            )
        }
    }

    @Suppress("DEPRECATION")
    private fun identitas(r: WifiManager.LocalOnlyHotspotReservation): Pair<String?, String?> {
        if (Build.VERSION.SDK_INT >= 30) return r.softApConfiguration.let { it.ssid to it.passphrase }
        return r.wifiConfiguration.let { it?.SSID?.trim('"') to it?.preSharedKey?.trim('"') }
    }
}

/** Alamat HP ini di jaringan lokal. Alamat dari operator seluler tidak ikut. */
fun alamatLokal(): List<String> = runCatching {
    NetworkInterface.getNetworkInterfaces().toList()
        .filter { it.isUp && !it.isLoopback && !it.isPointToPoint && !it.name.startsWith("rmnet") && !it.name.startsWith("ccmni") }
        .flatMap { it.inetAddresses.toList() }
        .filterIsInstance<Inet4Address>()
        .filter { it.isSiteLocalAddress }
        .mapNotNull { it.hostAddress }
        .distinct()
}.getOrDefault(emptyList())
