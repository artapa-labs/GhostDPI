package com.artapa.ghostdpi.vpn

interface SocketProtector {
    fun protect(fd: Int): Boolean
}

object NativeBridge {
    @Volatile
    private var loaded = false

    fun ensureLoaded(): Boolean {
        if (loaded) return true
        return synchronized(this) {
            if (loaded) return@synchronized true
            try {
                System.loadLibrary("ghostdpi_android")
                loaded = true
                true
            } catch (_: UnsatisfiedLinkError) {
                false
            }
        }
    }

    @JvmStatic
    external fun startEngine(configJson: String, protector: SocketProtector?): Int

    @JvmStatic
    external fun stopEngine()

    @JvmStatic
    external fun getStatsJson(): String

    @JvmStatic
    external fun getLogsJson(): String

    @JvmStatic
    external fun getCatalogJson(): String

    @JvmStatic
    external fun benchmarkDnsJson(idsJson: String, protector: SocketProtector?): String

    @JvmStatic
    external fun probeSiteJson(host: String, configJson: String, protector: SocketProtector?): String

    @JvmStatic
    external fun autoTuneJson(configJson: String, protector: SocketProtector?): String

    @JvmStatic
    external fun startSpeedTest(proxyPort: Int, authToken: String, protector: SocketProtector?)

    @JvmStatic
    external fun cancelSpeedTest()

    @JvmStatic
    external fun getSpeedTestJson(): String
}
