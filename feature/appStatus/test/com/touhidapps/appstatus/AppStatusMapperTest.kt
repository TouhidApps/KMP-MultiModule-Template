package com.touhidapps.appstatus

import com.touhidapps.appstatus.data.dto.AppStatusDto
import com.touhidapps.appstatus.data.dto.MaintenanceDto
import com.touhidapps.appstatus.data.dto.UpdateDto
import com.touhidapps.appstatus.data.mapper.toDomain
import com.touhidapps.appstatus.domain.model.MaintenancePhase
import com.touhidapps.appstatus.domain.model.UpdateType
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class AppStatusMapperTest {

    private fun updateOf(dto: UpdateDto) = AppStatusDto(update = dto).toDomain(T0).update
    private fun maintenanceOf(dto: MaintenanceDto) = AppStatusDto(maintenance = dto).toDomain(T0).maintenance
    private val https = "https://store.test/app"

    @Test
    fun knownUpdateTypesMap() {
        assertEquals(UpdateType.SOFT, updateOf(UpdateDto(type = "soft", storeUrl = https)).type)
        assertEquals(UpdateType.FORCE, updateOf(UpdateDto(type = "force", storeUrl = https)).type)
        assertEquals(UpdateType.NONE, updateOf(UpdateDto(type = "none", storeUrl = https)).type)
    }

    @Test
    fun unknownOrMissingTypeIsNone() {
        assertEquals(UpdateType.NONE, updateOf(UpdateDto(type = "forse", storeUrl = https)).type)
        assertEquals(UpdateType.NONE, AppStatusDto().toDomain(T0).update.type)
    }

    @Test
    fun updateWithoutAnHttpsStoreUrlIsNone() {
        assertEquals(UpdateType.NONE, updateOf(UpdateDto(type = "force", storeUrl = "http://store.test")).type)
        assertEquals(UpdateType.NONE, updateOf(UpdateDto(type = "soft", storeUrl = null)).type)
    }

    @Test
    fun blankTextsBecomeNullAndLongTextsAreCut() {
        val update = updateOf(UpdateDto(type = "soft", storeUrl = https, title = "  ", message = "x".repeat(500)))
        assertNull(update.customTitle)
        assertEquals(300, update.customMessage?.length)
    }

    @Test
    fun remindAfterHoursIsClamped() {
        assertEquals(1, updateOf(UpdateDto(type = "soft", storeUrl = https, remindAfterHours = 0)).remindAfterHours)
        assertEquals(168, updateOf(UpdateDto(type = "soft", storeUrl = https, remindAfterHours = 999)).remindAfterHours)
        assertEquals(24, updateOf(UpdateDto(type = "soft", storeUrl = https)).remindAfterHours)
    }

    @Test
    fun validMaintenanceMaps() {
        val info = assertNotNull(
            maintenanceOf(MaintenanceDto(id = "w1", phase = "active", startsAt = "2026-11-02T20:00:00Z", endsAt = "2026-11-02T22:00:00Z"))
        )
        assertEquals(MaintenancePhase.ACTIVE, info.phase)
        assertNotNull(info.endsAt)
    }

    @Test
    fun maintenanceWithBadDataIsDropped() {
        assertNull(maintenanceOf(MaintenanceDto(id = "w1", phase = "active", startsAt = "tomorrow")))
        assertNull(maintenanceOf(MaintenanceDto(id = null, phase = "active", startsAt = "2026-11-02T20:00:00Z")))
        assertNull(maintenanceOf(MaintenanceDto(id = "w1", phase = "soon", startsAt = "2026-11-02T20:00:00Z")))
    }
}
