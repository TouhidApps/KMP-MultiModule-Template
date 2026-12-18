package bd.kmp.common.platform

import kotlin.test.Test
import kotlin.test.assertTrue

class DeviceDetailsTest {

    @Test
    fun detailsAreShortAndNeverBlank() {
        val details = currentDeviceDetails()
        listOfNotNull(details.osVersion, details.model).forEach { value ->
            assertTrue(value.isNotBlank(), "blank value")
            assertTrue(value.length <= DeviceDetails.MAX_LENGTH, value)
        }
    }

    @Test
    fun longOrBlankValuesAreCleaned() {
        val details = DeviceDetails.of(osVersion = "  ", model = "x".repeat(150))
        assertTrue(details.osVersion == null)
        assertTrue(details.model?.length == DeviceDetails.MAX_LENGTH)
    }
}
