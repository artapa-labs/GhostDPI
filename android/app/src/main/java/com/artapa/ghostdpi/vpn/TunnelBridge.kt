package com.artapa.ghostdpi.vpn

/**
 * JNI bridge for MIT-licensed hev-socks5-tunnel (compiled with PKGNAME=com/artapa/ghostdpi/vpn CLSNAME=TunnelBridge).
 */
object TunnelBridge {
    @Volatile
    private var loaded = false

    fun ensureLoaded(): Boolean {
        if (loaded) return true
        return synchronized(this) {
            if (loaded) return@synchronized true
            try {
                System.loadLibrary("hev-socks5-tunnel")
                loaded = true
                true
            } catch (_: UnsatisfiedLinkError) {
                false
            }
        }
    }

    @JvmStatic
    external fun TProxyStartService(configPath: String, fd: Int): Boolean

    @JvmStatic
    external fun TProxyStopService(): Boolean

    @JvmStatic
    external fun TProxyIsRunning(): Boolean

    @JvmStatic
    external fun TProxyGetStats(): LongArray
}
