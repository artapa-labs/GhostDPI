# Keep JNI bridge classes and callback methods intact for libghostdpi_android.so and libhev-socks5-tunnel.so
-keep class com.artapa.ghostdpi.vpn.NativeBridge { *; }
-keep class com.artapa.ghostdpi.vpn.TunnelBridge { *; }
-keep interface com.artapa.ghostdpi.vpn.SocketProtector { *; }
-keep class * implements com.artapa.ghostdpi.vpn.SocketProtector {
    public boolean protect(int);
}
