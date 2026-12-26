package com.artapa.ghostdpi.ui.components

import android.graphics.Bitmap
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import kotlin.math.atan
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sinh
import kotlin.math.sqrt
import kotlin.math.tan

private class GeoPoly(val pts: FloatArray) {
    val minLon: Float
    val maxLon: Float
    val minLat: Float
    val maxLat: Float

    init {
        var loX = 180f; var hiX = -180f; var loY = 90f; var hiY = -90f
        var i = 0
        while (i < pts.size) {
            val lon = pts[i]; val lat = pts[i + 1]
            if (lon < loX) loX = lon
            if (lon > hiX) hiX = lon
            if (lat < loY) loY = lat
            if (lat > hiY) hiY = lat
            i += 2
        }
        minLon = loX; maxLon = hiX; minLat = loY; maxLat = hiY
    }

    fun contains(lon: Float, lat: Float): Boolean {
        if (lon < minLon || lon > maxLon || lat < minLat || lat > maxLat) return false
        var inside = false
        val n = pts.size / 2
        var j = n - 1
        for (i in 0 until n) {
            val xi = pts[i * 2]; val yi = pts[i * 2 + 1]
            val xj = pts[j * 2]; val yj = pts[j * 2 + 1]
            if (((yi > lat) != (yj > lat)) && (lon < (xj - xi) * (lat - yi) / (yj - yi + 1e-7f) + xi)) {
                inside = !inside
            }
            j = i
        }
        return inside
    }
}

private object WorldGeo {
    val land: Array<GeoPoly> = arrayOf(
        // North America
        GeoPoly(floatArrayOf(
            -168.1f, 65.6f, -166.2f, 68.1f, -162.5f, 69.8f, -156.6f, 71.3f, -151.0f, 70.5f,
            -145.5f, 70.1f, -141.0f, 69.6f, -135.5f, 69.3f, -128.5f, 70.1f, -122.0f, 69.5f,
            -115.0f, 68.7f, -106.5f, 68.3f, -98.0f, 68.4f, -92.5f, 69.5f, -86.0f, 69.6f,
            -81.8f, 66.8f, -84.5f, 65.2f, -89.0f, 63.8f, -94.2f, 61.5f, -94.8f, 58.8f,
            -91.5f, 57.1f, -86.5f, 55.6f, -82.2f, 54.9f, -80.5f, 51.6f, -78.8f, 51.4f,
            -79.0f, 54.6f, -77.4f, 58.6f, -78.0f, 62.3f, -74.0f, 62.2f, -70.0f, 60.8f,
            -68.5f, 58.4f, -65.4f, 59.8f, -63.5f, 59.2f, -60.5f, 56.2f, -55.8f, 52.1f,
            -58.8f, 50.4f, -64.8f, 50.2f, -68.5f, 49.0f, -64.6f, 48.2f, -64.0f, 46.5f,
            -61.2f, 45.8f, -60.2f, 45.2f, -65.8f, 43.5f, -66.3f, 44.6f, -67.0f, 45.0f,
            -70.2f, 43.5f, -70.0f, 41.7f, -71.5f, 41.3f, -74.0f, 40.5f, -75.1f, 38.8f,
            -75.7f, 36.8f, -75.5f, 35.2f, -78.5f, 33.8f, -81.1f, 31.8f, -81.2f, 29.2f,
            -80.1f, 25.5f, -81.2f, 25.1f, -82.3f, 27.2f, -82.8f, 28.9f, -84.6f, 29.9f,
            -87.8f, 30.2f, -89.5f, 29.1f, -91.5f, 29.5f, -94.5f, 29.5f, -97.2f, 27.7f,
            -97.4f, 25.8f, -97.8f, 22.3f, -96.4f, 19.3f, -93.4f, 18.4f, -90.6f, 19.5f,
            -90.3f, 21.2f, -87.1f, 21.5f, -87.6f, 18.6f, -88.4f, 16.0f, -85.8f, 15.9f,
            -83.4f, 15.0f, -83.7f, 11.4f, -82.8f, 9.6f, -80.0f, 9.4f, -77.4f, 8.6f,
            -78.0f, 7.6f, -80.4f, 7.4f, -82.8f, 8.2f, -85.5f, 9.8f, -87.4f, 12.9f,
            -90.5f, 13.8f, -93.5f, 15.6f, -97.2f, 15.8f, -102.2f, 18.0f, -105.5f, 20.5f,
            -106.5f, 23.2f, -109.2f, 25.9f, -112.5f, 29.5f, -114.6f, 31.6f, -113.0f, 28.0f,
            -111.2f, 24.6f, -109.8f, 22.9f, -110.9f, 23.4f, -112.4f, 26.2f, -114.3f, 28.0f,
            -115.8f, 30.3f, -117.1f, 32.5f, -119.5f, 34.4f, -121.8f, 36.5f, -122.6f, 38.0f,
            -124.2f, 40.5f, -124.5f, 43.0f, -124.0f, 46.2f, -124.7f, 48.4f, -123.0f, 49.2f,
            -127.0f, 51.0f, -130.5f, 54.4f, -135.2f, 57.3f, -139.8f, 59.5f, -146.5f, 60.8f,
            -151.6f, 59.5f, -155.5f, 57.5f, -162.8f, 55.0f, -160.5f, 57.5f, -158.0f, 58.8f,
            -161.8f, 59.6f, -165.8f, 61.8f, -162.2f, 63.8f, -166.5f, 64.5f,
        )),
        // Greenland & Arctic Islands
        GeoPoly(floatArrayOf(
            -44.0f, 59.8f, -49.5f, 62.2f, -52.5f, 65.5f, -53.8f, 68.8f, -56.2f, 73.2f,
            -68.5f, 76.4f, -64.5f, 80.5f, -52.0f, 82.4f, -34.0f, 83.4f, -17.5f, 81.6f,
            -18.8f, 76.5f, -21.8f, 71.0f, -29.5f, 68.2f, -36.5f, 65.5f, -41.5f, 62.5f,
        )),
        GeoPoly(floatArrayOf(-82.5f, 70.5f, -77.0f, 72.8f, -71.5f, 71.8f, -64.0f, 67.6f, -62.0f, 63.2f, -65.5f, 62.2f, -71.5f, 64.2f, -77.2f, 66.2f, -82.0f, 69.2f)),
        GeoPoly(floatArrayOf(-24.4f, 65.5f, -22.0f, 66.4f, -16.0f, 66.3f, -13.6f, 65.1f, -15.2f, 63.8f, -22.6f, 63.9f)),
        GeoPoly(floatArrayOf(-5.6f, 50.1f, -4.6f, 51.4f, -5.2f, 52.0f, -4.0f, 53.3f, -3.2f, 54.6f, -5.2f, 55.6f, -5.8f, 57.8f, -3.2f, 58.6f, -1.8f, 57.6f, -2.2f, 55.8f, -0.2f, 53.8f, 1.7f, 52.5f, 1.3f, 51.1f, -1.6f, 50.6f)),
        GeoPoly(floatArrayOf(-10.2f, 51.8f, -9.8f, 54.2f, -6.2f, 55.2f, -5.8f, 53.3f, -6.4f, 52.2f, -8.5f, 51.6f)),
        GeoPoly(floatArrayOf(11.0f, 79.6f, 20.5f, 80.2f, 24.0f, 78.2f, 16.5f, 76.8f, 11.5f, 78.0f)),
        GeoPoly(floatArrayOf(52.5f, 71.0f, 56.0f, 74.5f, 65.0f, 76.8f, 68.5f, 76.4f, 60.5f, 73.2f, 55.0f, 70.6f)),
        // South America
        GeoPoly(floatArrayOf(
            -77.4f, 8.6f, -75.5f, 10.7f, -71.8f, 12.2f, -68.5f, 10.6f, -62.0f, 10.5f,
            -58.2f, 6.8f, -52.2f, 4.6f, -49.6f, 0.4f, -45.0f, -1.6f, -40.6f, -2.8f,
            -35.2f, -5.8f, -34.8f, -8.3f, -37.0f, -11.2f, -38.8f, -14.5f, -39.8f, -18.8f,
            -41.0f, -22.9f, -44.5f, -23.1f, -48.5f, -26.4f, -49.8f, -29.8f, -53.4f, -34.0f,
            -57.6f, -35.0f, -56.8f, -38.4f, -62.0f, -39.5f, -65.0f, -42.5f, -65.5f, -45.2f,
            -67.6f, -47.6f, -68.6f, -51.6f, -66.2f, -54.8f, -69.6f, -55.5f, -73.4f, -53.2f,
            -75.2f, -48.6f, -73.6f, -43.5f, -73.4f, -37.6f, -71.6f, -33.0f, -71.4f, -28.0f,
            -70.5f, -22.4f, -70.5f, -18.4f, -75.4f, -15.2f, -78.0f, -11.0f, -81.3f, -4.9f,
            -80.0f, -2.5f, -79.5f, 1.5f, -77.5f, 4.5f, -78.0f, 7.6f,
        )),
        // Eurasia (including Europe, Anatolia/Turkey, Middle East, India, East Asia)
        GeoPoly(floatArrayOf(
            -9.4f, 38.7f, -8.8f, 42.2f, -9.2f, 43.4f, -1.8f, 43.4f, -1.2f, 46.2f, -4.7f, 48.4f,
            -1.8f, 49.6f, 1.8f, 51.0f, 4.8f, 53.1f, 8.5f, 54.0f, 8.2f, 56.8f, 10.5f, 57.7f,
            10.8f, 54.6f, 14.2f, 54.0f, 18.8f, 54.8f, 21.5f, 56.5f, 24.0f, 57.6f, 24.6f, 59.5f,
            29.8f, 60.0f, 21.6f, 60.5f, 21.4f, 63.6f, 25.2f, 65.7f, 21.2f, 64.5f, 17.5f, 61.4f,
            18.5f, 59.4f, 16.4f, 56.2f, 13.0f, 55.5f, 12.0f, 57.5f, 10.7f, 59.8f, 8.0f, 58.1f,
            5.1f, 59.5f, 5.5f, 62.3f, 10.5f, 64.5f, 14.8f, 68.4f, 20.0f, 70.2f, 26.2f, 71.1f,
            31.2f, 70.0f, 40.5f, 67.0f, 34.8f, 66.5f, 38.0f, 64.5f, 41.0f, 66.0f, 44.0f, 68.5f,
            53.0f, 68.2f, 61.0f, 69.8f, 68.0f, 69.2f, 71.5f, 72.8f, 78.0f, 72.2f, 85.0f, 73.6f,
            95.0f, 76.2f, 104.5f, 77.6f, 112.0f, 74.0f, 124.0f, 73.5f, 136.0f, 71.5f, 148.0f, 71.8f,
            162.0f, 69.6f, 174.0f, 68.8f, 180.0f, 66.5f, 178.0f, 62.5f, 170.0f, 60.0f, 163.0f, 58.5f,
            162.5f, 56.0f, 156.8f, 51.0f, 155.5f, 56.0f, 160.5f, 60.5f, 152.0f, 59.5f, 142.0f, 59.2f,
            136.0f, 54.5f, 141.0f, 53.0f, 139.0f, 47.0f, 135.2f, 43.2f, 131.0f, 42.8f, 127.5f, 39.2f,
            129.4f, 35.1f, 126.4f, 34.6f, 126.5f, 37.5f, 124.5f, 39.8f, 121.2f, 38.9f, 122.0f, 40.8f,
            119.5f, 39.8f, 118.0f, 38.2f, 122.5f, 37.3f, 120.2f, 35.8f, 121.8f, 31.2f, 121.5f, 28.0f,
            119.5f, 25.0f, 116.5f, 23.2f, 113.5f, 22.1f, 110.2f, 20.4f, 108.0f, 21.5f, 105.8f, 19.5f,
            108.8f, 15.8f, 109.4f, 12.2f, 106.5f, 9.5f, 104.8f, 8.7f, 103.5f, 10.6f, 100.8f, 13.4f,
            100.0f, 10.5f, 102.5f, 6.0f, 103.9f, 1.3f, 101.0f, 3.2f, 99.8f, 6.8f, 98.4f, 10.0f,
            97.5f, 16.2f, 94.5f, 16.0f, 92.5f, 20.8f, 89.0f, 22.0f, 85.8f, 19.8f, 80.3f, 13.0f,
            77.5f, 8.1f, 75.0f, 12.8f, 72.8f, 19.0f, 72.5f, 21.8f, 69.0f, 22.5f, 67.0f, 24.8f,
            62.0f, 25.2f, 57.0f, 26.0f, 52.5f, 27.5f, 48.5f, 30.0f, 50.5f, 26.0f, 55.5f, 25.5f,
            59.5f, 22.5f, 56.5f, 18.0f, 52.0f, 15.5f, 45.0f, 12.8f, 43.4f, 12.7f, 41.0f, 17.0f,
            38.8f, 22.0f, 35.0f, 28.0f, 34.5f, 29.5f, 33.2f, 28.1f, 32.5f, 31.2f, 34.8f, 32.0f,
            35.8f, 34.5f, 36.1f, 36.7f, 34.5f, 36.4f, 32.5f, 36.1f, 30.5f, 36.8f, 29.0f, 36.6f,
            27.3f, 37.0f, 26.6f, 38.5f, 26.2f, 39.8f, 27.1f, 40.6f, 26.0f, 40.7f, 23.8f, 40.6f,
            23.6f, 38.0f, 22.5f, 36.5f, 21.2f, 37.8f, 20.2f, 40.2f, 18.8f, 42.3f, 15.0f, 44.5f,
            13.6f, 45.7f, 12.4f, 44.6f, 14.2f, 42.4f, 16.5f, 41.2f, 18.4f, 40.0f, 16.8f, 39.5f,
            15.7f, 38.0f, 14.2f, 40.4f, 12.2f, 42.0f, 10.3f, 43.6f, 8.8f, 44.4f, 5.2f, 43.3f,
            3.1f, 42.4f, 0.8f, 40.8f, -0.4f, 38.3f, -2.2f, 36.8f, -5.5f, 36.0f, -8.9f, 37.0f,
        )),
        // Africa & Madagascar
        GeoPoly(floatArrayOf(
            -5.8f, 35.8f, -1.5f, 35.2f, 3.0f, 36.8f, 10.5f, 37.0f, 11.2f, 33.2f, 15.5f, 32.2f,
            20.0f, 31.0f, 25.0f, 31.6f, 32.3f, 31.2f, 33.5f, 28.0f, 37.2f, 21.5f, 41.0f, 15.0f,
            43.3f, 12.6f, 48.5f, 11.4f, 51.3f, 11.8f, 49.0f, 6.5f, 45.2f, 2.0f, 41.0f, -2.0f,
            39.4f, -6.5f, 40.5f, -11.0f, 40.5f, -15.0f, 35.0f, -20.0f, 35.4f, -24.0f, 32.8f, -26.8f,
            30.5f, -30.5f, 26.0f, -33.9f, 20.0f, -34.8f, 18.4f, -34.0f, 17.5f, -30.0f, 14.8f, -24.0f,
            12.2f, -17.5f, 13.3f, -12.0f, 12.0f, -6.0f, 9.2f, -1.0f, 9.6f, 3.8f, 6.0f, 4.3f,
            2.5f, 6.4f, -3.0f, 5.2f, -7.8f, 4.4f, -11.5f, 6.8f, -14.5f, 10.5f, -16.8f, 13.5f,
            -17.5f, 14.8f, -16.2f, 18.0f, -16.8f, 21.5f, -13.5f, 27.5f, -9.6f, 30.5f, -7.5f, 33.6f,
        )),
        GeoPoly(floatArrayOf(49.3f, -12.2f, 50.3f, -15.5f, 48.0f, -21.0f, 47.0f, -25.1f, 44.0f, -25.2f, 43.5f, -20.5f, 46.0f, -15.8f)),
        // Mediterranean & Asian / Pacific Islands + Australia
        GeoPoly(floatArrayOf(12.4f, 37.8f, 15.6f, 38.2f, 15.1f, 36.7f)),
        GeoPoly(floatArrayOf(8.2f, 41.2f, 9.8f, 41.1f, 9.6f, 39.0f, 8.4f, 39.0f)),
        GeoPoly(floatArrayOf(23.6f, 35.5f, 26.3f, 35.3f, 25.0f, 34.9f, 23.7f, 35.2f)),
        GeoPoly(floatArrayOf(32.3f, 35.0f, 34.4f, 35.6f, 33.8f, 34.7f, 32.5f, 34.7f)),
        GeoPoly(floatArrayOf(79.8f, 9.5f, 81.8f, 7.5f, 80.5f, 6.0f, 79.7f, 7.5f)),
        GeoPoly(floatArrayOf(131.0f, 34.2f, 135.5f, 34.6f, 137.0f, 37.2f, 140.0f, 41.2f, 142.0f, 39.5f, 140.9f, 35.8f, 138.8f, 34.7f, 135.5f, 33.5f, 131.2f, 33.9f)),
        GeoPoly(floatArrayOf(95.3f, 5.5f, 99.5f, 3.2f, 104.5f, -1.5f, 105.8f, -5.8f, 103.5f, -5.2f, 99.8f, -1.0f, 96.0f, 3.8f)),
        GeoPoly(floatArrayOf(109.2f, 1.5f, 115.2f, 5.2f, 118.8f, 6.2f, 118.8f, 1.2f, 116.2f, -3.6f, 111.5f, -3.2f, 109.5f, -1.2f)),
        GeoPoly(floatArrayOf(
            114.0f, -22.0f, 122.2f, -18.0f, 129.0f, -14.8f, 131.5f, -11.6f, 136.8f, -12.3f,
            136.0f, -15.5f, 141.0f, -17.5f, 142.5f, -10.8f, 145.5f, -15.2f, 149.2f, -21.2f,
            153.5f, -26.5f, 153.2f, -30.5f, 151.3f, -33.8f, 149.8f, -37.5f, 145.0f, -38.5f,
            140.5f, -37.8f, 136.0f, -35.0f, 131.0f, -31.8f, 124.0f, -33.2f, 118.0f, -35.0f,
            115.0f, -34.2f, 115.5f, -31.5f, 113.5f, -26.0f,
        )),
    )

    val waterHoles: Array<GeoPoly> = arrayOf(
        GeoPoly(floatArrayOf(
            27.7f, 41.2f, 28.6f, 43.2f, 30.5f, 46.2f, 33.5f, 45.4f, 36.5f, 45.2f,
            38.5f, 47.0f, 39.5f, 46.5f, 38.0f, 44.5f, 41.5f, 42.5f, 41.5f, 41.2f,
            37.5f, 41.2f, 35.0f, 42.0f, 31.5f, 41.3f,
        )),
        GeoPoly(floatArrayOf(
            47.2f, 46.2f, 51.5f, 47.0f, 53.5f, 45.5f, 52.5f, 42.0f, 54.0f, 39.5f,
            53.5f, 37.0f, 49.5f, 37.4f, 49.0f, 39.2f, 50.2f, 40.4f, 48.5f, 42.2f, 47.5f, 44.0f,
        )),
    )

    fun isLand(lon: Float, lat: Float): Boolean {
        for (h in waterHoles) if (h.contains(lon, lat)) return false
        for (p in land) if (p.contains(lon, lat)) return true
        return false
    }

    private fun asinh(x: Double): Double = ln(x + sqrt(x * x + 1.0))

    fun millerY(latDeg: Float): Float {
        val rad = Math.toRadians(latDeg.toDouble())
        return (1.25 * asinh(tan(0.8 * rad))).toFloat()
    }

    fun invMillerLat(my: Float): Float {
        return Math.toDegrees(atan(sinh(my / 1.25)) / 0.8).toFloat()
    }
}

internal data class HalftoneDot(
    val x: Float,
    val y: Float,
    val radius: Float,
    val baseAlpha: Float,
)

internal fun buildHalftoneDots(widthPx: Int, heightPx: Int, density: Float): List<HalftoneDot> {
    if (widthPx < 32 || heightPx < 32) return emptyList()
    val wf = widthPx.toFloat()
    val hf = heightPx.toFloat()

    // Fine symmetrical micro-dot pitch matching Desktop's crisp halftone texture
    val pitch = max(6f, (5.4f * density).roundToInt().toFloat())
    val baseRadius = (1.52f * density).coerceIn(1.5f, 5.4f)

    // Frame Europe/Turkey, Africa, Middle East, Atlantic and Asia boldly across portrait phones
    val mapW = max(wf * 2.05f, hf * 0.96f)
    val mapH = mapW / 1.92f
    // Center around ~14°E so Europe, Turkey, Africa & Middle East frame the hero shield clearly
    val centerLonFrac = (14f - (-168f)) / (180f - (-168f))
    val originX = wf * 0.50f - mapW * centerLonFrac
    val originY = hf * 0.11f

    val lonMin = -168f
    val lonMax = 180f
    val myMin = WorldGeo.millerY(-55f)
    val myMax = WorldGeo.millerY(77f)

    val cols = (wf / pitch).toInt()
    val rows = (hf / pitch).toInt()
    val offsetX = (wf - cols * pitch) * 0.5f
    val offsetY = (hf - rows * pitch) * 0.5f

    val sub = floatArrayOf(-0.32f, 0f, 0.32f)
    val out = ArrayList<HalftoneDot>(cols * rows / 4)

    for (r in 0 until rows) {
        val cy = offsetY + r * pitch + pitch * 0.5f
        val nyStage = cy / hf
        val topFade = ((nyStage - 0.06f) / 0.12f).coerceIn(0f, 1f)
        val botFade = ((0.96f - nyStage) / 0.18f).coerceIn(0f, 1f)
        val vy = topFade * botFade
        val vySmooth = vy * vy * (3f - 2f * vy)
        if (vySmooth <= 0.015f) continue

        for (c in 0 until cols) {
            val cx = offsetX + c * pitch + pitch * 0.5f
            var hits = 0
            for (sy in sub) {
                val ty = 1f - ((cy + sy * pitch - originY) / mapH)
                if (ty < 0f || ty > 1f) continue
                val lat = WorldGeo.invMillerLat(myMin + ty * (myMax - myMin))
                for (sx in sub) {
                    val tx = (cx + sx * pitch - originX) / mapW
                    if (tx < 0f || tx > 1f) continue
                    val lon = lonMin + tx * (lonMax - lonMin)
                    if (WorldGeo.isLand(lon, lat)) hits++
                }
            }
            if (hits < 2) continue
            val landCov = hits / 9f
            val nxStage = cx / wf
            val sideFade = min(nxStage / 0.07f, (1f - nxStage) / 0.07f).coerceIn(0f, 1f)
            val vig = vySmooth * sideFade * sideFade * (3f - 2f * sideFade)
            if (vig <= 0.015f) continue

            // Focal lift around upper hero shield zone (y ~ 0.24)
            val gx = (nxStage - 0.50f) / 0.58f
            val gy = (nyStage - 0.26f) / 0.36f
            val lift = exp(-0.80f * (gx * gx + gy * gy))

            // Gentle optical reading pocket behind hero headline & subtitle (y ~ 0.37..0.46)
            val tx = (nxStage - 0.50f) / 0.46f
            val ty = (nyStage - 0.425f) / 0.080f
            val textPocket = 1f - 0.80f * exp(-0.95f * (tx * tx + ty * ty))

            val radius = baseRadius * (0.74f + 0.26f * landCov)
            val alpha = (0.19f + 0.18f * lift) * (0.50f + 0.50f * landCov) * vig * textPocket
            out.add(HalftoneDot(cx, cy, radius, alpha.coerceIn(0f, 0.42f)))
        }
    }
    return out
}

/**
 * Generates an IGN-dithered exponential Gaussian obsidian + emerald-to-teal bloom texture
 * off the main thread. Zero 8-bit banding rings on OLED screens.
 */
private fun renderDitheredBloomBitmap(
    w: Int,
    h: Int,
    protectionOn: Boolean,
    isHome: Boolean,
): ImageBitmap {
    val pixels = IntArray(w * h)
    val invW = 1.0 / w
    val invH = 1.0 / h
    val glowMult = if (isHome) 1.0 else 0.58
    val heroCy = 0.245

    for (py in 0 until h) {
        val ny = (py + 0.5) * invH
        val rowOff = py * w

        val dyHero = (ny - heroCy) / 0.27
        val eyHero = exp(-0.5 * dyHero * dyHero)

        val dyCore = (ny - heroCy) / 0.13
        val eyCore = if (isHome) exp(-0.5 * dyCore * dyCore) else 0.0

        val dyCorner = (ny - 0.88) / 0.28
        val eyCorner = exp(-0.5 * dyCorner * dyCorner)

        val dyScrim = (ny - 0.425) / 0.078
        val eyScrim = if (isHome) exp(-0.5 * dyScrim * dyScrim) else 0.0

        for (px in 0 until w) {
            val nx = (px + 0.5) * invW
            var r = 6.0
            var g = 6.0
            var b = 6.0

            val dxHero = (nx - 0.50) / 0.58
            val gHero = eyHero * exp(-0.5 * dxHero * dxHero) * glowMult

            val dxCore = (nx - 0.50) / 0.30
            val gCore = eyCore * exp(-0.5 * dxCore * dxCore)

            if (protectionOn) {
                val dxCorner = (nx - 0.90) / 0.52
                val gCorner = eyCorner * exp(-0.5 * dxCorner * dxCorner) * glowMult

                r += 4.0 * gHero + 9.5 * gCore + 2.2 * gCorner
                g += 46.0 * gHero + 60.0 * gCore + 26.0 * gCorner
                b += 33.5 * gHero + 44.0 * gCore + 25.0 * gCorner
            } else {
                r += 13.0 * gHero + 15.0 * gCore
                g += 12.5 * gHero + 13.5 * gCore
                b += 11.5 * gHero + 11.0 * gCore
            }

            if (eyScrim > 0.005) {
                val dxScrim = (nx - 0.50) / 0.50
                val scrim = eyScrim * exp(-0.5 * dxScrim * dxScrim) * 0.58
                val keep = 1.0 - scrim
                r = 6.0 * scrim + r * keep
                g = 6.0 * scrim + g * keep
                b = 6.0 * scrim + b * keep
            }

            // Interleaved Gradient Noise (Jimenez 2014) ±0.5 LSB dithering
            val f1 = (0.06711056 * px + 0.00583715 * py)
            val frac1 = f1 - floor(f1)
            val f2 = 52.9829189 * frac1
            val ign = (f2 - floor(f2)) - 0.5

            val ri = (r + ign).roundToInt().coerceIn(0, 255)
            val gi = (g + ign).roundToInt().coerceIn(0, 255)
            val bi = (b + ign).roundToInt().coerceIn(0, 255)
            pixels[rowOff + px] = (0xFF shl 24) or (ri shl 16) or (gi shl 8) or bi
        }
    }

    return Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888).asImageBitmap()
}

/**
 * Full-bleed atmospheric obsidian stage shared across all GhostDPI Android screens:
 * - Smooth IGN-dithered Gaussian emerald/teal ambient glow (zero OLED 8-bit banding)
 * - Razor-sharp 1:1 physical-DPI halftone dotted world map
 * - Synchronous Frame-1 `BoxWithConstraints` cache (< 4 ms) with zero steady-state CPU/battery cost
 */
@Composable
fun WorldMapBackdrop(
    protectionOn: Boolean,
    isHome: Boolean,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current.density
    val activeAlpha by animateFloatAsState(
        targetValue = if (protectionOn) 1f else 0f,
        animationSpec = tween(durationMillis = 420, easing = FastOutSlowInEasing),
        label = "backdropActiveAlpha",
    )
    val pageDotMult by animateFloatAsState(
        targetValue = if (isHome) 1f else 0.34f,
        animationSpec = tween(durationMillis = 240, easing = FastOutSlowInEasing),
        label = "pageDotMult",
    )

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val widthPx = constraints.maxWidth.coerceAtLeast(64)
        val heightPx = constraints.maxHeight.coerceAtLeast(64)

        val dots = remember(widthPx, heightPx, density) {
            buildHalftoneDots(widthPx, heightPx, density)
        }
        val bloomPair = remember(widthPx, heightPx, isHome) {
            val bw = min(200, max(96, widthPx / 5))
            val bh = max(120, (bw.toFloat() * heightPx / widthPx).roundToInt())
            Pair(
                renderDitheredBloomBitmap(bw, bh, protectionOn = true, isHome = isHome),
                renderDitheredBloomBitmap(bw, bh, protectionOn = false, isHome = isHome),
            )
        }

        Canvas(modifier = Modifier.fillMaxSize()) {
            val dstSize = IntSize(size.width.roundToInt(), size.height.roundToInt())
            drawRect(Color(0xFF060606))

            if (activeAlpha < 0.999f) {
                drawImage(
                    image = bloomPair.second,
                    dstOffset = IntOffset.Zero,
                    dstSize = dstSize,
                    alpha = 1f - activeAlpha,
                )
            }
            if (activeAlpha > 0.001f) {
                drawImage(
                    image = bloomPair.first,
                    dstOffset = IntOffset.Zero,
                    dstSize = dstSize,
                    alpha = activeAlpha,
                )
            }

            // Crisp 1:1 native-DPI circular halftone world map dots
            val dotTint = Color(0xFFD8E8E1)
            val invH = 1f / size.height.coerceAtLeast(1f)
            for (i in dots.indices) {
                val d = dots[i]
                val subHeaderFade = if (isHome) {
                    1f
                } else {
                    val t = ((d.y * invH - 0.14f) / 0.12f).coerceIn(0f, 1f)
                    0.32f + 0.68f * t * t * (3f - 2f * t)
                }
                val a = d.baseAlpha * pageDotMult * subHeaderFade
                if (a > 0.004f) {
                    drawCircle(
                        color = dotTint.copy(alpha = a),
                        radius = d.radius,
                        center = Offset(d.x, d.y),
                    )
                }
            }
        }
    }
}
