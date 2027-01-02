package id.konvoiku.app

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.location.LocationListener
import android.location.LocationManager
import android.net.wifi.WifiManager
import android.os.BatteryManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.telephony.TelephonyManager
import android.util.Log
import id.konvoiku.inti.Awal
import id.konvoiku.inti.Mesin
import id.konvoiku.inti.Pengikat
import id.konvoiku.inti.StatusTeman
import id.konvoiku.inti.Undangan
import id.konvoiku.inti.Wifi
import id.konvoiku.inti.bacaKode
import id.konvoiku.inti.rahasiaBaru
import id.konvoiku.inti.tulisKode
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

fun catat(apa: String, e: Throwable) = Log.w("Konvoiku", "$apa: $e")

/** Yang perlu diketahui layar. */
data class Keadaan(
    val jalan: Boolean = false,
    val pusat: Boolean = false,
    val kode: String? = null,
    /** Kedua HP memakai WiFi yang sudah ada, bukan hotspot dari aplikasi. */
    val satuWifi: Boolean = false,
    val masalah: String? = null,
    val bisaUlang: Boolean = false,
    val teman: List<StatusTeman> = emptyList(),
    val bisu: Boolean = false,
    val suara: String = "",
    val mikrofon: Boolean = true,
    val gps: Boolean = false,
    val arahku: Float? = null,
    val mulai: Long = 0,
    /** Catatan perjalanan yang baru selesai, supaya hasilnya langsung dibuka. */
    val selesai: String? = null,
)

/** Layanan latar yang menjaga suara dan lokasi tetap jalan dengan layar mati. */
class Perjalanan : Service() {
    private val utama = Handler(Looper.getMainLooper())
    private var mesin: Mesin? = null
    private var suara: Suara? = null
    private var ucap: Ucap? = null
    private var hotspot: Hotspot? = null
    private var sambungan: Sambungan? = null
    private var bangun: PowerManager.WakeLock? = null
    private val kunciWifi = mutableListOf<WifiManager.WifiLock>()
    private var undangan: Undangan? = null
    private var jalanCatatan = ""
    private var terakhirGps = 0L

    /** Keadaan terakhir yang sudah diucapkan, per teman. */
    private val diucapkan = mutableMapOf<ULong, Boolean>()

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            BUAT -> mulai(null, intent.getBooleanExtra(SATU_WIFI, false))
            GABUNG -> mulai(intent.getStringExtra(KODE), false)
            BISU -> aturBisu(!papan.value.bisu)
            ULANG -> ulang()
            SELESAI -> selesai()
        }
        return START_NOT_STICKY
    }

    private fun mulai(kode: String?, satuWifi: Boolean) {
        if (mesin != null) return
        val simpan = Simpanan(this)
        NotificationManager::class.java.let { getSystemService(it) }
            .createNotificationChannel(NotificationChannel(SALURAN, "Perjalanan berjalan", NotificationManager.IMPORTANCE_LOW))
        try {
            if (Build.VERSION.SDK_INT >= 30) {
                startForeground(1, notifikasi("Menyiapkan"), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE or ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION)
            } else {
                startForeground(1, notifikasi("Menyiapkan"))
            }
            val u = kode?.let { bacaKode(it) }
            val rahasia = u?.rahasia ?: rahasiaBaru()
            val berkas = simpan.catatanBaru()
            jalanCatatan = berkas.path
            val peran = if (u == null) "HP pusat" else "HP teman"
            val m = Mesin.mulai(
                Awal(simpan.nama.ifBlank { "Tanpa nama" }, simpan.anggota, rahasia, berkas.path, "${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}, $peran, ${simpan.letak.lowercase()}"),
            )
            mesin = m
            papan.value = Keadaan(jalan = true, pusat = u == null, satuWifi = satuWifi || u?.wifi == null && u != null, mulai = SystemClock.elapsedRealtime())
            tahanBangun()
            ucap = Ucap(this)
            suara = Suara(this, m::kirimSuara, m::ambilSuara, { nama -> papan.update { it.copy(suara = nama) } }, m::kejadian).also { it.mulai() }
            dengarkanGps()
            if (u == null) jadiPusat(m, rahasia, simpan.nama, satuWifi) else gabung(m, u)
            utama.postDelayed(::detak, 500)
        } catch (e: Exception) {
            catat("mulai", e)
            papan.value = Keadaan(masalah = e.message ?: "Perjalanan gagal dimulai")
            bersihkan()
            stopSelf()
        }
    }

    private fun jadiPusat(m: Mesin, rahasia: ByteArray, nama: String, satuWifi: Boolean) {
        val port = m.jadiPusat(PORT.toUShort())
        fun tampilkan(wifi: Wifi?) {
            val u = Undangan(rahasia, port, alamatLokal(), wifi, nama)
            undangan = u
            val ada = wifi != null || u.alamat.isNotEmpty()
            papan.update {
                it.copy(
                    kode = if (ada) tulisKode(u) else null,
                    masalah = if (ada) null else "HP ini belum tersambung ke WiFi mana pun. Nyalakan WiFi atau hotspotnya dulu.",
                    bisaUlang = !ada,
                )
            }
        }
        if (satuWifi) {
            // Kalau HP ini menumpang WiFi lain, penerus paketnya diikat ke WiFi itu. Kalau HP ini yang jadi hotspot, tidak perlu.
            sambungan?.tutup()
            sambungan = Sambungan(this, null, tersambung = { _, ikat ->
                m.ikatPusat(ikat)
                tampilkan(null)
            }, putus = {}, kabar = m::kejadian).also { it.mulai() }
            return tampilkan(null)
        }
        hotspot = Hotspot(this, siap = { ssid, sandi ->
            m.kejadian("Hotspot menyala")
            tampilkan(Wifi(ssid, sandi))
        }, mati = { alasan ->
            m.kejadian(alasan)
            papan.update {
                it.copy(
                    kode = null, bisaUlang = true,
                    masalah = "$alasan. Kalau tetap gagal, nyalakan hotspot dari pengaturan HP, selesaikan ini, lalu pilih Pakai router atau WiFi yang sama.",
                )
            }
            ucap?.katakan("Hotspot mati. Buka aplikasinya untuk menyalakan lagi.", false)
        }).also { it.nyalakan() }
    }

    private fun gabung(m: Mesin, u: Undangan) {
        undangan = u
        sambungan = Sambungan(
            this, u.wifi,
            tersambung = { gerbang, ikat: Pengikat ->
                papan.update { it.copy(masalah = null, bisaUlang = false) }
                runCatching { m.sambung((u.alamat + gerbang).distinct(), u.port, ikat) }.onFailure { catat("sambung", it) }
            },
            putus = { papan.update { it.copy(masalah = "WiFi HP pusat di luar jangkauan. Nanti tersambung sendiri.", bisaUlang = true) } },
            kabar = { apa ->
                m.kejadian(apa)
                if (apa == Sambungan.BELUM) papan.update { it.copy(masalah = apa, bisaUlang = true) }
            },
        ).also { it.mulai() }
    }

    private fun ulang() {
        papan.update { it.copy(masalah = null, bisaUlang = false) }
        val m = mesin ?: return
        if (!papan.value.pusat) sambungan?.minta() else {
            hotspot?.tutup()
            hotspot = null
            jadiPusat(m, undangan?.rahasia ?: return selesai(), Simpanan(this).nama, papan.value.satuWifi)
        }
    }

    private fun aturBisu(ya: Boolean) {
        mesin?.bisu(ya) ?: return
        papan.update { it.copy(bisu = ya) }
        segarkanNotifikasi()
    }

    @SuppressLint("WakelockTimeout")
    private fun tahanBangun() {
        bangun = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "konvoiku:perjalanan").apply { acquire(PALING_LAMA) }
        val wifi = applicationContext.getSystemService(WifiManager::class.java)
        // Yang pertama menahan WiFi dari mode hemat daya di Android lama, yang kedua di Android baru.
        @Suppress("DEPRECATION")
        for (mode in listOf(WifiManager.WIFI_MODE_FULL_HIGH_PERF, WifiManager.WIFI_MODE_FULL_LOW_LATENCY)) {
            kunciWifi += wifi.createWifiLock(mode, "konvoiku:$mode").apply { runCatching { acquire() } }
        }
    }

    private val pendengarGps = LocationListener { l ->
        terakhirGps = SystemClock.elapsedRealtime()
        mesin?.posisi(
            l.latitude, l.longitude, if (l.hasAccuracy()) l.accuracy else 255f, if (l.hasSpeed()) l.speed else 0f,
            if (l.hasBearing()) l.bearing else null, l.time.toULong(),
        )
        // Arah dari GPS baru bisa dipercaya saat bergerak.
        if (l.hasBearing() && l.speed > 1.5f) papan.update { it.copy(arahku = l.bearing) }
    }

    @SuppressLint("MissingPermission")
    private fun dengarkanGps() {
        val lokasi = getSystemService(LocationManager::class.java)
        runCatching { lokasi.requestLocationUpdates(LocationManager.GPS_PROVIDER, 1_000, 0f, pendengarGps, Looper.getMainLooper()) }
            .onFailure { catat("gps", it) }
    }

    /** Dua kali per detik: menyegarkan layar, mencatat keadaan HP, dan mengucapkan yang berubah. */
    private fun detak() {
        val m = mesin ?: return
        utama.postDelayed(::detak, 500)
        val teman = m.status()
        val kini = SystemClock.elapsedRealtime()
        papan.update { it.copy(teman = teman, gps = terakhirGps > 0 && kini - terakhirGps < 5_000, mikrofon = suara?.mikrofonHidup != false) }
        val baterai = getSystemService(BatteryManager::class.java).getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)
        m.keadaanHp(
            baterai.takeIf { it in 0..100 }?.toUByte(),
            getSystemService(PowerManager::class.java).isInteractive,
            sambungan?.rssi,
            sinyalSeluler(),
        )
        ucapkanPerubahan(teman)
        if (kini - papan.value.mulai > PALING_LAMA) selesai()
    }

    private fun sinyalSeluler(): Boolean? = runCatching {
        getSystemService(TelephonyManager::class.java).signalStrength?.let { it.level > 0 }
    }.getOrNull()

    private fun ucapkanPerubahan(teman: List<StatusTeman>) {
        for (t in teman) {
            val lama = diucapkan[t.anggota]
            // Lima detik, supaya putus sekejap tidak diumumkan.
            val hidup = if (t.tersambung) true else if (t.diamMs > 5_000u) false else lama ?: continue
            if (hidup == lama) continue
            diucapkan[t.anggota] = hidup
            val kalimat = when {
                lama == null && hidup -> "${t.nama} bergabung"
                hidup -> "${t.nama} tersambung lagi"
                else -> "Sambungan ke ${t.nama} putus"
            }
            ucap?.katakan(kalimat, hidup)
            segarkanNotifikasi()
        }
        val hilang = diucapkan.keys - teman.map { it.anggota }.toSet()
        if (hilang.isNotEmpty()) {
            diucapkan -= hilang
            ucap?.katakan("Satu teman selesai", true)
            segarkanNotifikasi()
        }
    }

    private fun selesai() {
        val ada = mesin != null
        bersihkan()
        papan.value = Keadaan(selesai = jalanCatatan.takeIf { ada })
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun bersihkan() {
        utama.removeCallbacksAndMessages(null)
        runCatching { getSystemService(LocationManager::class.java).removeUpdates(pendengarGps) }
        suara?.berhenti()
        mesin?.berhenti()
        sambungan?.tutup()
        hotspot?.tutup()
        ucap?.tutup()
        kunciWifi.forEach { if (it.isHeld) it.release() }
        kunciWifi.clear()
        bangun?.let { if (it.isHeld) it.release() }
        mesin = null
        suara = null
        sambungan = null
        hotspot = null
        ucap = null
        bangun = null
        diucapkan.clear()
    }

    override fun onDestroy() {
        bersihkan()
        if (papan.value.jalan) papan.value = Keadaan(selesai = jalanCatatan)
        super.onDestroy()
    }

    private fun segarkanNotifikasi() {
        val t = papan.value.teman
        val isi = when {
            t.isEmpty() -> "Menunggu teman bergabung"
            t.all { it.tersambung } -> "Tersambung dengan " + t.joinToString { it.nama }
            else -> "Putus dari " + t.filter { !it.tersambung }.joinToString { it.nama }
        }
        getSystemService(NotificationManager::class.java).notify(1, notifikasi(isi))
    }

    private fun notifikasi(isi: String): Notification {
        fun aksi(nama: String, no: Int) =
            PendingIntent.getService(this, no, Intent(this, Perjalanan::class.java).setAction(nama), PendingIntent.FLAG_IMMUTABLE)
        val buka = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, SALURAN)
            .setSmallIcon(R.drawable.notif)
            .setContentTitle("Konvoiku sedang jalan")
            .setContentText(isi)
            .setContentIntent(buka)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .addAction(Notification.Action.Builder(null, if (papan.value.bisu) "Nyalakan mikrofon" else "Bisukan", aksi(BISU, 1)).build())
            .addAction(Notification.Action.Builder(null, "Selesai", aksi(SELESAI, 2)).build())
            .build()
    }

    companion object {
        private const val SALURAN = "perjalanan"
        private const val BUAT = "buat"
        private const val GABUNG = "gabung"
        private const val BISU = "bisu"
        private const val ULANG = "ulang"
        private const val SELESAI = "selesai"
        private const val KODE = "kode"
        private const val SATU_WIFI = "satu_wifi"
        private const val PORT = 47_770
        private const val PALING_LAMA = 12 * 60 * 60 * 1000L

        private val papan = MutableStateFlow(Keadaan())
        val keadaan: StateFlow<Keadaan> = papan.asStateFlow()

        fun buat(c: Context, satuWifi: Boolean) = kirim(c) { setAction(BUAT).putExtra(SATU_WIFI, satuWifi) }
        fun gabung(c: Context, kode: String) = kirim(c) { setAction(GABUNG).putExtra(KODE, kode) }
        fun bisu(c: Context) = kirim(c) { setAction(BISU) }
        fun ulang(c: Context) = kirim(c) { setAction(ULANG) }
        fun selesai(c: Context) = kirim(c) { setAction(SELESAI) }
        fun hasilDibuka() = papan.update { it.copy(selesai = null) }
        fun masalahDibaca() = papan.update { it.copy(masalah = null) }

        private fun kirim(c: Context, isi: Intent.() -> Unit) {
            val i = Intent(c, Perjalanan::class.java).apply(isi)
            if (i.action == BUAT || i.action == GABUNG) c.startForegroundService(i) else c.startService(i)
        }
    }
}
