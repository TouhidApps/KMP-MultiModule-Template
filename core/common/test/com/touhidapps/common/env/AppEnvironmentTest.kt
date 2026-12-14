package com.touhidapps.common.env

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class AppEnvironmentTest {

    private fun env(name: EnvName) = AppEnvironment(
        name = name,
        baseUrl = "https://test.local/",
        webUrl = "https://test.local/",
        isDebug = name == EnvName.UAT,
        versionName = "1.1.1",
        versionCode = 12,
        supabaseUrl = null,
        supabasePublishableKey = null,
    )

    @Test
    fun uatShowsEnvironmentInVersionLabel() {
        assertEquals("v1.1.1 (UAT)", env(EnvName.UAT).versionLabel)
    }

    @Test
    fun prodShowsPlainVersionLabel() {
        assertEquals("v1.1.1", env(EnvName.PROD).versionLabel)
    }

    @Test
    fun titleSuffixIsEmptyOnlyInProd() {
        assertEquals(" (UAT)", env(EnvName.UAT).titleSuffix)
        assertEquals("", env(EnvName.PROD).titleSuffix)
    }

    @Test
    fun isProductionOnlyForProd() {
        assertTrue(env(EnvName.PROD).isProduction)
        assertFalse(env(EnvName.UAT).isProduction)
    }
}
