package bd.kmp.appstatus

import bd.kmp.appstatus.data.repository.AppStatusRepositoryImpl
import bd.kmp.appstatus.domain.model.AppStatus
import bd.kmp.appstatus.domain.model.MaintenancePhase
import bd.kmp.appstatus.domain.model.UpdateType
import bd.kmp.common.config.RemoteConfigValues
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.config.AppConfig
import bd.kmp.network.config.AppConfigRepository
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.time.Duration.Companion.hours

class AppStatusRepositoryImplTest {

    private class FakeAppConfigRepository(
        var result: ResultNet<AppConfig, NetworkError>,
    ) : AppConfigRepository {
        var refreshes = 0
            private set

        override suspend fun refresh(): ResultNet<AppConfig, NetworkError> {
            refreshes++
            return result
        }
    }

    private val clock = FakeClock()
    private val store = FakeLocalStore()

    private fun config(status: String?) = ResultNet.Success(
        AppConfig(values = RemoteConfigValues(), status = status?.let { Json.parseToJsonElement(it) as JsonElement }),
    )

    private val soft = """{"update":{"type":"soft","latestVersion":"1.2.0","latestBuild":15,"storeUrl":"https://store.test/app"},"maintenance":null}"""

    private fun repository(config: FakeAppConfigRepository) = AppStatusRepositoryImpl(config, store, clock)

    @Test
    fun theStatusComesFromTheOneConfigCall() = runTest {
        val config = FakeAppConfigRepository(config(soft))

        val result = repository(config).check()

        assertEquals(1, config.refreshes)
        val status = assertIs<ResultNet.Success<AppStatus>>(result).data
        assertEquals(UpdateType.SOFT, status.update.type)
        assertEquals(T0, status.checkedAt)
    }

    @Test
    fun maintenanceIsRead() = runTest {
        val body = """{"update":{"type":"none"},"maintenance":{"id":"w1","phase":"active","startsAt":"2026-11-02T19:00:00Z"}}"""
        val result = repository(FakeAppConfigRepository(config(body))).check()
        assertEquals(MaintenancePhase.ACTIVE, assertIs<ResultNet.Success<AppStatus>>(result).data.maintenance?.phase)
    }

    @Test
    fun noStatusInTheConfigMeansNothingToShow() = runTest {
        val result = repository(FakeAppConfigRepository(config(null))).check()
        val status = assertIs<ResultNet.Success<AppStatus>>(result).data
        assertEquals(UpdateType.NONE, status.update.type)
        assertEquals(null, status.maintenance)
    }

    @Test
    fun successIsCached() = runTest {
        repository(FakeAppConfigRepository(config(soft))).check()
        assertEquals(UpdateType.SOFT, store.status?.update?.type)
    }

    @Test
    fun aStatusOfTheWrongShapeIsAnError() = runTest {
        val result = repository(FakeAppConfigRepository(config("""["not","an","object"]"""))).check()
        assertIs<ResultNet.Error<NetworkError>>(result)
    }

    @Test
    fun offlineUsesACachedForceUpdateOfAnyAge() = runTest {
        store.status = status(update(UpdateType.FORCE), checkedAt = T0)
        clock.advance(500.hours)
        val result = repository(FakeAppConfigRepository(ResultNet.Error(NetworkError.NoInternet()))).check()
        assertEquals(UpdateType.FORCE, assertIs<ResultNet.Success<AppStatus>>(result).data.update.type)
    }

    @Test
    fun offlineIgnoresAStaleSoftUpdate() = runTest {
        store.status = status(update(UpdateType.SOFT), checkedAt = T0)
        clock.advance(25.hours)
        val result = repository(FakeAppConfigRepository(ResultNet.Error(NetworkError.NoInternet()))).check()
        assertIs<ResultNet.Error<NetworkError>>(result)
    }
}
