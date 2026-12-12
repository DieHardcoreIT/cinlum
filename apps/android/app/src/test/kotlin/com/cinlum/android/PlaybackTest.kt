package com.cinlum.android

import org.junit.Assert.assertEquals
import org.junit.Test

class PlaybackTest {
    @Test fun pinchAccumulatesAndKeepsControlsInRange() {
        assertEquals(2.25f, scaledZoom(scaledZoom(1f, 1.5f), 1.5f))
        assertEquals(0.5f, scaledZoom(1f, 0.1f))
        assertEquals(3f, scaledZoom(2f, 2f))
        assertEquals(2f, scaledZoom(2f, Float.NaN))
        assertEquals("125%", zoomLabel(1.25f))
    }

    @Test fun doubleTapLeavesTheMiddleForTransportControls() {
        assertEquals(-10_000L, tapSkip(0.25f))
        assertEquals(0L, tapSkip(0.5f))
        assertEquals(10_000L, tapSkip(0.85f))
    }
}
