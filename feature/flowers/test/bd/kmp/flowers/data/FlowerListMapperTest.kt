package bd.kmp.flowers.data

import bd.kmp.flowers.data.datasource.remote.dto.FlowerDto
import bd.kmp.flowers.data.datasource.remote.dto.FlowersDto
import bd.kmp.flowers.data.mapper.toDomain
import bd.kmp.flowers.fakes.flowerDto
import kotlin.test.Test
import kotlin.test.assertEquals

class FlowerListMapperTest {

    @Test
    fun mapsAllFieldsAndJoinsTheImageUrl() {
        val model = FlowersDto(listOf(flowerDto(1, "Rose"))).toDomain().flowers.single()
        assertEquals(1, model.id)
        assertEquals("Rose", model.name)
        assertEquals("https://test.local/img/Rose.jpg", model.imageUrl)
        assertEquals(listOf("red"), model.attributes)
        assertEquals(true, model.isActive)
    }

    @Test
    fun missingFieldsGetSafeDefaults() {
        val model = FlowersDto(listOf(FlowerDto(id = 3))).toDomain().flowers.single()
        assertEquals("", model.name)
        assertEquals("", model.details)
        assertEquals("", model.imageUrl)
        assertEquals(emptyList(), model.attributes)
        assertEquals(false, model.isActive)
    }

    @Test
    fun itemsWithoutAnIdAreDropped() {
        val flowers = FlowersDto(listOf(flowerDto(null, "Ghost"), flowerDto(2, "Lily"))).toDomain().flowers
        assertEquals(listOf(2), flowers.map { it.id })
    }
}
