package id.konvoiku.app

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.ImageFormat
import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.media.ImageReader
import android.os.Handler
import android.os.HandlerThread
import android.util.Size
import android.view.Surface
import android.view.TextureView

/** Pemindai kode QR: kamera belakang, dan pencarian kode di tiap gambar. */
@SuppressLint("ViewConstructor")
class Kamera(context: Context, private val ketemu: (String) -> Unit, private val gagal: () -> Unit) :
    TextureView(context), TextureView.SurfaceTextureListener {
    private val manajer = context.getSystemService(CameraManager::class.java)
    private val utas = HandlerThread("kamera").apply { start() }
    private val kerja = Handler(utas.looper)
    private var alat: CameraDevice? = null
    private var pembaca: ImageReader? = null
    private var ukuran = Size(1280, 720)
    private var sudah = false

    init {
        surfaceTextureListener = this
    }

    override fun onSurfaceTextureAvailable(s: SurfaceTexture, l: Int, t: Int) {
        luruskan(l, t)
        buka(s)
    }

    override fun onSurfaceTextureSizeChanged(s: SurfaceTexture, l: Int, t: Int) = luruskan(l, t)
    override fun onSurfaceTextureUpdated(s: SurfaceTexture) = Unit
    override fun onSurfaceTextureDestroyed(s: SurfaceTexture): Boolean {
        tutup()
        return true
    }

    @SuppressLint("MissingPermission")
    private fun buka(permukaan: SurfaceTexture) = runCatching {
        val id = manajer.cameraIdList.firstOrNull {
            manajer.getCameraCharacteristics(it)[CameraCharacteristics.LENS_FACING] == CameraCharacteristics.LENS_FACING_BACK
        } ?: manajer.cameraIdList.first()
        val pilihan = manajer.getCameraCharacteristics(id)[CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP]!!
            .getOutputSizes(ImageFormat.YUV_420_888)
        ukuran = pilihan.filter { it.width in 960..1920 }.minByOrNull { kotlin.math.abs(it.width * it.height - 1280 * 720) } ?: pilihan.first()
        luruskan(width, height)
        permukaan.setDefaultBufferSize(ukuran.width, ukuran.height)
        val baca = ImageReader.newInstance(ukuran.width, ukuran.height, ImageFormat.YUV_420_888, 2)
        pembaca = baca
        baca.setOnImageAvailableListener({ r ->
            r.acquireLatestImage()?.use { g ->
                if (sudah) return@use
                val p = g.planes[0]
                val b = ByteArray(p.buffer.remaining()).also { p.buffer.get(it) }
                // Baris terakhir boleh lebih pendek dari yang lain.
                val penuh = if (b.size < p.rowStride * g.height) b.copyOf(p.rowStride * g.height) else b
                bacaQr(penuh, p.rowStride, g.width, g.height)?.let { isi ->
                    sudah = true
                    post { ketemu(isi) }
                }
            }
        }, kerja)
        manajer.openCamera(id, object : CameraDevice.StateCallback() {
            override fun onOpened(c: CameraDevice) {
                alat = c
                runCatching { mulai(c, Surface(permukaan), baca.surface) }.onFailure { lapor(it) }
            }
            override fun onDisconnected(c: CameraDevice) = c.close()
            override fun onError(c: CameraDevice, e: Int) {
                c.close()
                lapor(IllegalStateException("kamera $e"))
            }
        }, kerja)
    }.onFailure { lapor(it) }.let { }

    @Suppress("DEPRECATION")
    private fun mulai(c: CameraDevice, layar: Surface, baca: Surface) {
        c.createCaptureSession(listOf(layar, baca), object : CameraCaptureSession.StateCallback() {
            override fun onConfigured(s: CameraCaptureSession) {
                val minta = c.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW).apply {
                    addTarget(layar)
                    addTarget(baca)
                    set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE)
                }
                runCatching { s.setRepeatingRequest(minta.build(), null, kerja) }.onFailure { lapor(it) }
            }
            override fun onConfigureFailed(s: CameraCaptureSession) = lapor(IllegalStateException("sesi kamera"))
        }, kerja)
    }

    private fun lapor(e: Throwable) {
        catat("kamera", e)
        post { gagal() }
    }

    /** Memenuhi layar tanpa memelarkan gambar. Gambar kamera mendatar, sedangkan layarnya tegak. */
    private fun luruskan(l: Int, t: Int) {
        if (l == 0 || t == 0) return
        val asliL = ukuran.height.toFloat()
        val asliT = ukuran.width.toFloat()
        val skala = maxOf(l / asliL, t / asliT)
        setTransform(Matrix().apply { setScale(asliL * skala / l, asliT * skala / t, l / 2f, t / 2f) })
    }

    private fun tutup() {
        sudah = true
        runCatching { alat?.close() }
        alat = null
        kerja.post {
            pembaca?.close()
            pembaca = null
            utas.quitSafely()
        }
    }
}
