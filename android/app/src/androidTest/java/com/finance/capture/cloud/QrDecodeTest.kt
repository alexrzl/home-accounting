package com.finance.capture.cloud

import android.graphics.Bitmap
import android.graphics.Color
import android.util.Base64
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.google.android.gms.tasks.Tasks
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.common.InputImage
import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/**
 * QR-пайплайн pairing без камеры: генерируем QR (ZXing) → декодируем ML Kit → разбираем payload.
 * Проверяет связку «QR от PC → PairingPayload».
 */
@RunWith(AndroidJUnit4::class)
class QrDecodeTest {

    @Test
    fun generatedQrDecodesToParsablePayload() {
        val keyB64 = Base64.encodeToString(ByteArray(32) { 1 }, Base64.NO_WRAP)
        val json = "{\"schema_version\":1,\"provider\":\"local\",\"url\":\"\",\"root\":\"\"," +
            "\"family_key_b64\":\"$keyB64\"}"

        val size = 512
        val matrix = QRCodeWriter().encode(json, BarcodeFormat.QR_CODE, size, size)
        val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        for (x in 0 until size) {
            for (y in 0 until size) {
                bitmap.setPixel(x, y, if (matrix[x, y]) Color.BLACK else Color.WHITE)
            }
        }

        val scanner = BarcodeScanning.getClient()
        val barcodes = Tasks.await(scanner.process(InputImage.fromBitmap(bitmap, 0)))

        val raw = barcodes.firstOrNull()?.rawValue
        assertEquals(json, raw)
        val payload = PairingPayload.parse(raw!!)
        assertEquals("local", payload.provider)
        assertEquals(keyB64, payload.familyKeyB64)
    }
}
