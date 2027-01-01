package id.konvoiku.app

import android.annotation.SuppressLint
import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.MacAddress
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import android.net.wifi.WifiNetworkSpecifier
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import id.konvoiku.inti.Pengikat
import id.konvoiku.inti.Wifi
import java.net.Inet4Address

/**
 * Menyambungkan HP teman ke WiFi HP pusat, dan menyambung lagi sendiri setelah keluar jangkauan.
 *
 * `hotspot` kosong berarti kedua HP sudah ada di satu WiFi, jadi cukup menunggu WiFi-nya hidup.
 */
class Sambungan(
    context: Context,
    private val hotspot: Wifi?,
    private val tersambung: (gerbang: List<String>, pengikat: Pengikat) -> Unit,
    private val putus: () -> Unit,
    private val kabar: (String) -> Unit,
) {
    private val app = context.applicationContext
    private val jaringan = app.getSystemService(ConnectivityManager::class.java)
    private val wifi = app.getSystemService(WifiManager::class.java)
    private val utama = Handler(Looper.getMainLooper())
    private var panggilan: Panggilan? = null
    private var bssid: MacAddress? = null
    private var gagal = 0
    private var ditutup = false
    private var mulaiMinta = 0L
    private var terakhirPindai = 0L

    /** Kuat sinyal dalam dBm, kalau diketahui. */
    @Volatile var rssi: Int? = null
        private set

    /** Pernah tersambung, jadi Android sudah menyimpan persetujuannya. */
    var pernah = false
        private set

    fun mulai() = minta()

    fun tutup() {
        ditutup = true
        utama.removeCallbacksAndMessages(null)
        lepas()
    }

    private fun lepas() {
        panggilan?.let { runCatching { jaringan.unregisterNetworkCallback(it) } }
        panggilan = null
        rssi = null
    }

    /** Dipanggil juga dari tombol Sambungkan lagi. */
    fun minta() {
        if (ditutup) return
        utama.removeCallbacksAndMessages(null)
        lepas()
        mulaiMinta = SystemClock.elapsedRealtime()
        val p = Panggilan()
        panggilan = p
        val dasar = NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        runCatching {
            if (hotspot == null) {
                jaringan.registerNetworkCallback(dasar.build(), p, utama)
            } else {
                val ap = WifiNetworkSpecifier.Builder().setSsid(hotspot.nama).setWpa2Passphrase(hotspot.sandi)
                // Persetujuan Android melekat ke satu pemancar, jadi setelah pernah tersambung disebutkan persis.
                bssid?.takeIf { gagal < 3 }?.let { ap.setBssid(it) }
                jaringan.requestNetwork(dasar.setNetworkSpecifier(ap.build()).build(), p, utama)
            }
        }.onFailure {
            catat("minta wifi", it)
            kabar("WiFi tidak bisa diminta")
            utama.postDelayed(::minta, 5_000)
        }
    }

    /**
     * Setelah putus, permintaan baru hanya dikirim kalau hotspotnya kelihatan lagi. Kalau tidak, Android bisa
     * menampilkan jendela "mencari perangkat" di tengah jalan.
     */
    private fun tungguKelihatan() {
        if (ditutup) return
        if (kelihatan()) return minta()
        val kini = SystemClock.elapsedRealtime()
        // Android membatasi empat pemindaian per dua menit.
        if (kini - terakhirPindai > 31_000) {
            terakhirPindai = kini
            @Suppress("DEPRECATION") runCatching { wifi.startScan() }
        }
        utama.postDelayed(::tungguKelihatan, 1_500)
    }

    @SuppressLint("MissingPermission")
    private fun kelihatan(): Boolean = runCatching {
        val batas = (SystemClock.elapsedRealtime() - 6_000) * 1000
        @Suppress("DEPRECATION")
        wifi.scanResults.any { it.SSID == hotspot!!.nama && it.timestamp > batas }
    }.getOrDefault(false)

    private inner class Panggilan : Dasar() {
        private var hidup: Network? = null

        override fun onLinkPropertiesChanged(network: Network, sifat: LinkProperties) {
            // Alamatnya baru ada setelah DHCP selesai, jadi inilah saat yang tepat, bukan onAvailable.
            if (panggilan !== this || hidup == network) return
            if (sifat.linkAddresses.none { it.address is Inet4Address }) return
            hidup = network
            pernah = true
            gagal = 0
            kabar("WiFi tersambung setelah ${(SystemClock.elapsedRealtime() - mulaiMinta) / 1000} detik")
            tersambung(gerbang(sifat), Ikat(network))
        }

        override fun onCapabilitiesChanged(network: Network, c: NetworkCapabilities) {
            if (panggilan !== this) return
            val info = c.transportInfo as? WifiInfo ?: return
            rssi = info.rssi.takeIf { it in -120..0 }
            runCatching { MacAddress.fromString(info.bssid) }.getOrNull()
                ?.takeIf { it.toString() != "02:00:00:00:00:00" }?.let { bssid = it }
        }

        override fun onLost(network: Network) {
            if (panggilan !== this || hidup != network) return
            hidup = null
            rssi = null
            kabar("WiFi putus")
            putus()
            // Sekali langsung dicoba, karena putusnya sering hanya sekejap.
            if (hotspot != null) utama.postDelayed(::minta, 500)
        }

        override fun onUnavailable() {
            if (panggilan !== this) return
            gagal++
            lepas()
            if (!pernah) return kabar(BELUM)
            tungguKelihatan()
        }
    }

    private fun gerbang(s: LinkProperties): List<String> = buildList {
        if (Build.VERSION.SDK_INT >= 30) s.dhcpServerAddress?.hostAddress?.let(::add)
        s.routes.mapNotNull { it.gateway as? Inet4Address }.filter { !it.isAnyLocalAddress }.mapNotNullTo(this) { it.hostAddress }
    }.distinct()

    /** Supaya paketnya lewat WiFi ini, bukan lewat kuota seluler. */
    private class Ikat(private val network: Network) : Pengikat {
        override fun ikat(fd: Int) {
            runCatching { ParcelFileDescriptor.fromFd(fd).use { network.bindSocket(it.fileDescriptor) } }.onFailure { catat("ikat", it) }
        }
    }

    /** Mulai Android 12, kuat sinyal dan pemancarnya hanya diberikan kalau diminta begini. */
    private open class Dasar : ConnectivityManager.NetworkCallback {
        constructor() : super(if (Build.VERSION.SDK_INT >= 31) FLAG_INCLUDE_LOCATION_INFO else 0)
    }

    companion object {
        const val BELUM = "Belum tersambung ke WiFi HP pusat"
    }
}
