package com.example.multicrate

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import uniffi.multi_crate_api.ApiException
import uniffi.multi_crate_api.checkedSqrt
import uniffi.multi_crate_api.distance
import uniffi.multi_crate_api.newCounter
import uniffi.multi_crate_core.Point
import java.io.File

class ApiTest {
    init {
        val raw = System.getProperty("uniffi.native") ?: error("uniffi.native is not set")
        val runfiles = File(System.getenv("TEST_SRCDIR"))
        val workspace = System.getenv("TEST_WORKSPACE") ?: "_main"
        val native = listOf(File(runfiles, raw), File(runfiles, "$workspace/$raw"))
            .firstOrNull { it.exists() }
            ?: error("Native library not found for $raw")
        System.setProperty("jna.library.path", native.parent)
    }

    @Test
    fun distanceUsesExternalTypes() {
        assertEquals(5.0, distance(Point(0.0, 0.0), Point(3.0, 4.0)), 0.0001)
    }

    @Test
    fun counterFromExternalCrate() {
        val counter = newCounter()
        assertEquals(1UL, counter.increment())
        assertEquals(2UL, counter.increment())
    }

    @Test
    fun errorsAndResults() {
        assertEquals(3.0, checkedSqrt(9), 0.0001)
        assertThrows(ApiException::class.java) { checkedSqrt(-1) }
    }
}
