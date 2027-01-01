package id.konvoiku.app

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.bluetooth.BluetoothManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.location.LocationManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.maxLength
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import id.konvoiku.inti.bacaHasil
import id.konvoiku.inti.bacaKode
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private class Syarat(val nama: String, val sebab: String, val tombol: String, val buka: () -> Unit)

private fun Context.punya(izin: String) = checkSelfPermission(izin) == PackageManager.PERMISSION_GRANTED

private val IZIN = buildList {
    add(Manifest.permission.RECORD_AUDIO)
    add(Manifest.permission.ACCESS_FINE_LOCATION)
    add(Manifest.permission.ACCESS_COARSE_LOCATION)
    if (Build.VERSION.SDK_INT >= 33) {
        add(Manifest.permission.NEARBY_WIFI_DEVICES)
        add(Manifest.permission.POST_NOTIFICATIONS)
    }
}

/** Setelan tambahan per merek, karena tiap merek punya penghemat baterai sendiri di luar Android. */
private class Merek(val nama: String, val langkah: String, val buka: List<Intent>)

private fun merekIni(): Merek? = when (Build.MANUFACTURER.lowercase()) {
    "xiaomi", "redmi", "poco" -> Merek(
        "Mulai otomatis",
        "Nyalakan untuk Konvoiku Uji. Letaknya di Setelan, Aplikasi, Mulai otomatis di latar belakang.",
        listOf(Intent().setComponent(ComponentName("com.miui.securitycenter", "com.miui.permcenter.autostart.AutoStartManagementActivity"))),
    )
    "samsung" -> Merek(
        "Jangan ditidurkan",
        "Tambahkan Konvoiku Uji ke aplikasi yang tidak pernah tidur. Letaknya di Pengaturan, Perawatan perangkat, Baterai, Batas penggunaan latar belakang.",
        listOf(Intent("com.samsung.android.sm.ACTION_OPEN_CHECKABLE_LISTACTIVITY").setPackage("com.samsung.android.lool").putExtra("activity_type", 2)),
    )
    "infinix", "tecno", "itel" -> Merek(
        "Mulai otomatis",
        "Nyalakan untuk Konvoiku Uji. Letaknya di Pengaturan, Manajemen aplikasi, Setelan lainnya, Manajemen mulai otomatis.",
        listOf(Intent(Settings.ACTION_MANAGE_APPLICATIONS_SETTINGS)),
    )
    else -> null
}

@SuppressLint("BatteryLife")
private fun Context.syarat(mintaIzin: () -> Unit): List<Syarat> = buildList {
    fun pengaturan(aksi: String) = runCatching { startActivity(Intent(aksi)) }
    fun tentangAplikasi() = runCatching {
        startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
    }
    if (IZIN.any { !punya(it) }) {
        add(Syarat("Izin dasar", "Mikrofon, lokasi, WiFi sekitar, dan notifikasi.", "Izinkan", mintaIzin))
    }
    if (!getSystemService(LocationManager::class.java).isLocationEnabled) {
        add(Syarat("Lokasi HP mati", "Hotspot dan jarak butuh ini.", "Nyalakan") { pengaturan(Settings.ACTION_LOCATION_SOURCE_SETTINGS) })
    }
    if (!getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(packageName)) {
        add(
            Syarat("Penghemat baterai", "Tanpa ini HP bisa mematikan obrolan saat layarnya mati.", "Bebaskan") {
                runCatching {
                    startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.fromParts("package", packageName, null)))
                }.onFailure { tentangAplikasi() }
            },
        )
    }
    val p = getSharedPreferences("konvoiku", Context.MODE_PRIVATE)
    val merek = merekIni()
    if (merek != null && !p.getBoolean("setelan_merek", false)) {
        add(
            Syarat(merek.nama, merek.langkah, "Buka") {
                // Android tidak memberi tahu hasilnya, jadi cukup diingatkan sekali.
                p.edit().putBoolean("setelan_merek", true).apply()
                if (merek.buka.none { i -> runCatching { startActivity(i) }.isSuccess }) tentangAplikasi()
            },
        )
    }
}

/** Coded PHY, mode jarak jauh Bluetooth. Belum dipakai, hanya ditampilkan supaya kelihatan HP mana yang punya. */
private fun bluetoothJauh(c: Context): String {
    val alat = c.getSystemService(BluetoothManager::class.java)?.adapter
    // Kalau Bluetooth-nya mati, Android selalu menjawab tidak ada.
    if (runCatching { alat?.isEnabled }.getOrNull() == false) return "Bluetooth jarak jauh: nyalakan Bluetooth untuk mengeceknya"
    return when (runCatching { alat?.isLeCodedPhySupported }.getOrNull()) {
        true -> "Bluetooth jarak jauh: ada"
        false -> "Bluetooth jarak jauh: tidak ada"
        null -> "Bluetooth jarak jauh: tidak diketahui"
    }
}

fun tanggal(ms: Long): String = SimpleDateFormat("d MMM, HH.mm", Locale.forLanguageTag("id-ID")).format(Date(ms))
fun lama(detik: Int): String = if (detik < 60) "$detik detik" else "${detik / 60} menit" + if (detik % 60 > 0) " ${detik % 60} detik" else ""

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun LayarMulai(masalah: String?, buat: (satuWifi: Boolean) -> Unit, gabung: () -> Unit, hasil: (String) -> Unit) {
    val c = LocalContext.current
    val simpan = remember { Simpanan(c) }
    val isian = rememberTextFieldState(simpan.nama)
    val nama = isian.text.toString()
    LaunchedEffect(nama) { simpan.nama = nama }
    var letak by remember { mutableStateOf(simpan.letak) }
    var segar by remember { mutableIntStateOf(0) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { segar++ }
    val minta = rememberLauncherForActivityResult(RequestMultiplePermissions()) { jawab ->
        segar++
        // Setelah dua kali ditolak Android tidak bertanya lagi, jadi langsung dibukakan pengaturannya.
        val buntu = jawab.any { (izin, ya) -> !ya && (c as? Activity)?.shouldShowRequestPermissionRationale(izin) == false }
        if (buntu) {
            runCatching {
                c.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", c.packageName, null)))
            }
        }
    }
    val kurang = remember(segar) { c.syarat { minta.launch(IZIN.filter { !c.punya(it) }.toTypedArray()) } }
    val catatan = remember(segar) { simpan.catatan().take(20).mapNotNull { f -> bacaHasil(f.path)?.let { f to it } } }
    val siap = nama.isNotBlank() && IZIN.filter { it != "android.permission.POST_NOTIFICATIONS" }.all { c.punya(it) }
    val fokus = LocalFocusManager.current

    Column(
        Modifier.fillMaxSize().safeDrawingPadding().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = 18.dp),
        Arrangement.spacedBy(14.dp),
    ) {
        Spacer(Modifier.height(10.dp))
        Column {
            Teks("Konvoiku", ukuran = 34.sp, tebal = FontWeight.ExtraBold)
            Teks("Versi uji ${BuildConfig.VERSION_NAME}, tanpa internet", warnanya = warna.redup)
        }
        masalah?.let {
            Kartu(latar = warna.latarAwas) {
                Teks(it, warnanya = warna.awas, tebal = FontWeight.SemiBold)
                Spacer(Modifier.height(10.dp))
                Tombol("Mengerti", utama = false, tinggi = 48.dp, ukuran = 16.sp) { Perjalanan.masalahDibaca() }
            }
        }
        Kartu {
            Teks("Namamu di rombongan", tebal = FontWeight.SemiBold)
            Spacer(Modifier.height(8.dp))
            BasicTextField(
                isian,
                Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(warna.latar).padding(16.dp)
                    .semantics { contentDescription = "Nama" },
                inputTransformation = InputTransformation.maxLength(20),
                textStyle = TextStyle(warna.tulisan, 18.sp, FontWeight.SemiBold),
                lineLimits = TextFieldLineLimits.SingleLine,
                cursorBrush = SolidColor(warna.utama),
                keyboardOptions = KeyboardOptions(KeyboardCapitalization.Words, imeAction = ImeAction.Done),
                onKeyboardAction = { fokus.clearFocus() },
                decorator = { dalam ->
                    Box {
                        if (nama.isEmpty()) Teks("Misalnya Budi", warnanya = warna.redup, ukuran = 18.sp)
                        dalam()
                    }
                },
            )
            Spacer(Modifier.height(16.dp))
            Teks("Letak HP ini saat dites", tebal = FontWeight.SemiBold)
            Spacer(Modifier.height(8.dp))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Simpanan.LETAK.forEach { l -> Keping(l, l == letak) { letak = l; simpan.letak = l } }
            }
        }
        AnimatedVisibility(kurang.isNotEmpty()) {
            Kartu {
                Teks("Siapkan HP dulu", tebal = FontWeight.SemiBold)
                kurang.forEach { s ->
                    Spacer(Modifier.height(14.dp))
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Column(Modifier.weight(1f)) {
                            Teks(s.nama, tebal = FontWeight.SemiBold)
                            Teks(s.sebab, ukuran = 14.sp, warnanya = warna.redup)
                        }
                        Tombol(s.tombol, utama = false, tinggi = 48.dp, ukuran = 15.sp, klik = s.buka)
                    }
                }
            }
        }
        Tombol("Buat rombongan", Modifier.fillMaxWidth(), aktif = siap) { buat(false) }
        Tombol("Gabung lewat QR", Modifier.fillMaxWidth(), utama = false, aktif = siap, klik = gabung)
        if (!siap) {
            Teks(
                if (nama.isBlank()) "Isi namamu dulu." else "Izin dasarnya diperlukan dulu.",
                Modifier.fillMaxWidth(), 14.sp, warnanya = warna.redup, rata = TextAlign.Center,
            )
        }
        Box(
            Modifier.fillMaxWidth().heightIn(min = 48.dp).clip(RoundedCornerShape(16.dp)).clickable(enabled = siap) { buat(true) },
            Alignment.Center,
        ) { Teks("Pakai router atau WiFi yang sama", ukuran = 15.sp, tebal = FontWeight.SemiBold, warnanya = if (siap) warna.utama else warna.redup) }
        Kartu {
            Teks("HP ini", tebal = FontWeight.SemiBold)
            Teks("${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}", ukuran = 14.sp, warnanya = warna.redup)
            Teks(remember(segar) { bluetoothJauh(c) }, ukuran = 14.sp, warnanya = warna.redup)
        }
        if (catatan.isNotEmpty()) {
            Judul("Hasil tes", Modifier.padding(top = 6.dp))
            catatan.forEach { (f, h) ->
                Kartu(Modifier.clickable { hasil(f.path) }, dalam = androidx.compose.foundation.layout.PaddingValues(16.dp)) {
                    Teks(tanggal(h.mulaiMs.toLong()), tebal = FontWeight.SemiBold)
                    val isi = when {
                        h.teman.isEmpty() -> "Tidak ada teman yang tersambung"
                        else -> h.teman.joinToString { t -> t.nama + (t.jarakBagusM?.let { ": bagus sampai $it m" } ?: "") }
                    }
                    Teks("${lama(h.lamaDetik.toInt())}. $isi", ukuran = 14.sp, warnanya = warna.redup)
                    if (!h.selesaiWajar) Teks("Berhenti sendiri sebelum diselesaikan", ukuran = 14.sp, warnanya = warna.awas)
                }
            }
        }
        Spacer(Modifier.height(20.dp))
    }
}

@Composable
fun LayarPindai(ketemu: (String) -> Unit, kembali: () -> Unit) {
    val c = LocalContext.current
    var boleh by remember { mutableStateOf(c.punya(Manifest.permission.CAMERA)) }
    var rusak by remember { mutableStateOf(false) }
    val minta = rememberLauncherForActivityResult(RequestPermission()) { boleh = it }
    Column(Modifier.fillMaxSize().safeDrawingPadding().padding(18.dp), Arrangement.spacedBy(16.dp)) {
        Judul("Pindai QR di HP pusat")
        Box(Modifier.fillMaxWidth().weight(1f).clip(RoundedCornerShape(28.dp)).background(warna.kartu), Alignment.Center) {
            when {
                rusak -> Teks("Kameranya tidak bisa dibuka. Tutup aplikasi lain yang memakai kamera, lalu coba lagi.", Modifier.padding(24.dp), rata = TextAlign.Center)
                boleh -> AndroidView({ Kamera(it, ketemu) { rusak = true } }, Modifier.fillMaxSize())
                else -> Column(Modifier.padding(24.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) {
                    Teks("Kamera hanya dipakai untuk membaca kode QR.", rata = TextAlign.Center)
                    Tombol("Izinkan kamera") { minta.launch(Manifest.permission.CAMERA) }
                }
            }
        }
        Tombol("Kembali", Modifier.fillMaxWidth(), utama = false, klik = kembali)
    }
}

@Composable
fun LayarYakin(kode: String, gabung: () -> Unit, kembali: () -> Unit) {
    val c = LocalContext.current
    val isi = remember(kode) { runCatching { bacaKode(kode) } }
    val kurang = Simpanan(c).nama.isBlank() || IZIN.filter { it != "android.permission.POST_NOTIFICATIONS" }.any { !c.punya(it) }
    Column(Modifier.fillMaxSize().safeDrawingPadding().padding(18.dp), Arrangement.spacedBy(16.dp, Alignment.CenterVertically)) {
        val u = isi.getOrNull()
        Kartu(dalam = androidx.compose.foundation.layout.PaddingValues(24.dp)) {
            when {
                u == null -> Teks(isi.exceptionOrNull()?.message ?: "Kode QR-nya tidak bisa dibaca.", ukuran = 18.sp)
                kurang -> Teks("Isi nama dan izinkan dulu yang diperlukan di layar awal, lalu pindai lagi.", ukuran = 18.sp)
                else -> {
                    Teks("Gabung rombongan ${u.namaPusat.ifBlank { "ini" }}?", ukuran = 24.sp, tebal = FontWeight.Bold)
                    Spacer(Modifier.height(10.dp))
                    Teks("Semua anggota akan melihat posisimu dan mendengar suaramu sampai kamu menekan selesai.")
                    u.wifi?.let {
                        Spacer(Modifier.height(10.dp))
                        Teks("Setelah ini Android bertanya soal WiFi ${it.nama}. Pilih Hubungkan.", warnanya = warna.redup)
                    }
                }
            }
        }
        if (u != null && !kurang) Tombol("Gabung", Modifier.fillMaxWidth(), klik = gabung)
        Tombol("Kembali", Modifier.fillMaxWidth(), utama = false, klik = kembali)
    }
}
