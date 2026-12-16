package com.finance.capture.ui.camera

import android.content.Context
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlinx.coroutines.suspendCancellableCoroutine
import java.io.File
import java.util.UUID
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

sealed interface CameraState {
    data object Off : CameraState
    data object Starting : CameraState
    data object Ready : CameraState
    data class Error(val message: String) : CameraState
}

/**
 * CameraX-сессия для hero-карточки «Захвата»: один Preview + ImageCapture на всю
 * вкладку. Привязка к lifecycle — в [EmbeddedCameraPreview]; при уходе с экрана
 * сессия освобождается.
 */
class EmbeddedCameraController(private val context: Context) {

    val previewView: PreviewView = PreviewView(context).apply {
        scaleType = PreviewView.ScaleType.FILL_CENTER
    }

    private val imageCapture = ImageCapture.Builder()
        .setCaptureMode(ImageCapture.CAPTURE_MODE_MINIMIZE_LATENCY)
        .build()

    private var provider: ProcessCameraProvider? = null

    var state: CameraState by mutableStateOf(CameraState.Off)
        private set

    fun bind(provider: ProcessCameraProvider, lifecycleOwner: LifecycleOwner) {
        this.provider = provider
        state = CameraState.Starting
        runCatching {
            provider.unbindAll()
            val preview = Preview.Builder().build().also {
                it.setSurfaceProvider(previewView.surfaceProvider)
            }
            provider.bindToLifecycle(
                lifecycleOwner,
                CameraSelector.DEFAULT_BACK_CAMERA,
                preview,
                imageCapture,
            )
            state = CameraState.Ready
        }.onFailure { error ->
            state = CameraState.Error(error.message ?: "Камера недоступна")
        }
    }

    fun fail(error: Throwable) {
        state = CameraState.Error(error.message ?: "Камера недоступна")
    }

    fun release() {
        provider?.unbindAll()
        provider = null
        state = CameraState.Off
    }

    /** Снимок в `filesDir/receipts`; сжатие делает вызывающая сторона. */
    suspend fun capture(): File {
        val directory = File(context.filesDir, "receipts").apply { mkdirs() }
        val file = File(directory, "receipt-${UUID.randomUUID()}.jpg")
        val options = ImageCapture.OutputFileOptions.Builder(file).build()
        return suspendCancellableCoroutine { continuation ->
            imageCapture.takePicture(
                options,
                ContextCompat.getMainExecutor(context),
                object : ImageCapture.OnImageSavedCallback {
                    override fun onImageSaved(outputFileResults: ImageCapture.OutputFileResults) {
                        if (continuation.isActive) continuation.resume(file)
                    }

                    override fun onError(exception: ImageCaptureException) {
                        if (continuation.isActive) continuation.resumeWithException(exception)
                    }
                },
            )
        }
    }
}

@Composable
fun EmbeddedCameraPreview(
    controller: EmbeddedCameraController,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current

    DisposableEffect(controller) {
        var disposed = false
        val future = ProcessCameraProvider.getInstance(context)
        future.addListener({
            if (!disposed) {
                runCatching { future.get() }
                    .onSuccess { provider -> controller.bind(provider, lifecycleOwner) }
                    .onFailure { error -> controller.fail(error) }
            }
        }, ContextCompat.getMainExecutor(context))
        onDispose {
            disposed = true
            controller.release()
        }
    }

    AndroidView(
        factory = { controller.previewView },
        modifier = modifier,
    )
}
