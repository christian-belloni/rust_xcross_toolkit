package com.example.hello

import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import uniffi.hello_world.add
import java.io.File

class HelloWorldTest {
    @Before
    fun setUp() {
        val raw = System.getProperty("uniffi.native") ?: error("uniffi.native is not set")
        val runfiles = File(System.getenv("TEST_SRCDIR"))
        val workspace = System.getenv("TEST_WORKSPACE") ?: "_main"
        val native = listOf(File(runfiles, raw), File(runfiles, "$workspace/$raw"))
            .firstOrNull { it.exists() }
            ?: error("Native library not found for $raw")
        System.setProperty("jna.library.path", native.parent)
    }

    @Test
    fun addsNumbers() {
        assertEquals(5L, add(2UL, 3UL).toLong())
    }
}
