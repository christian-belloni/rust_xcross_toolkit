package com.example.app

import android.app.Activity
import android.os.Bundle
import android.widget.TextView
import uniffi.hello.add

class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(
            TextView(this).apply {
                text = "2 + 3 = ${add(2UL, 3UL)}"
            },
        )
    }
}
