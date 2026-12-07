package com.finance.capture.cloud

import android.content.Context
import java.io.File

object CloudClientFactory {

    fun create(context: Context, settings: CloudSettings): CloudClient = when (settings.provider) {
        CloudSettingsStore.PROVIDER_WEBDAV ->
            WebDavClient(settings.url, settings.root, settings.token)

        else -> LocalFolderClient(File(context.filesDir, "cloud-sim"))
    }
}
