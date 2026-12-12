package com.cinlum.android

import android.app.Application
import android.content.Context
import uniffi.cinlum_core.CinlumEngine

class CinlumApplication : Application() {
    companion object {
        @JvmStatic private external fun initTls(context: Context)
    }

    val engine by lazy {
        System.loadLibrary("cinlum_core")
        initTls(this)
        CinlumEngine(noBackupFilesDir.absolutePath)
    }
}
