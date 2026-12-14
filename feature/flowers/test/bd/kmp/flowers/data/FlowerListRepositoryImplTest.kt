package bd.kmp.flowers.data

import bd.kmp.flowers.data.datasource.remote.source.FlowerListSource
import bd.kmp.flowers.data.repository.FlowerListRepositoryImpl
import bd.kmp.flowers.fakes.FakeFlowerListApi
import bd.kmp.network.HttpStatusException
import bd.kmp.network.NetworkConfig
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.createHttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs

class FlowerListRepositoryImplTest {

    @Test
    fun getFlowersReturnsMappedModels() = runTest {
        val result = FlowerListRepositoryImpl(FakeFlowerListApi()).getFlowers()
        val flowers = assertIs<ResultNet.Success<*>>(result).data
        assertEquals(2, (flowers as bd.kmp.flowers.domain.model.FlowersModel).flowers.size)
    }

    @Test
    fun httpErrorBecomesTypedError() = runTest {
        val api = FakeFlowerListApi(response = { throw HttpStatusException(500, "") })
        val result = FlowerListRepositoryImpl(api).getFlowers()
        assertIs<NetworkError.ServerError>(assertIs<ResultNet.Error<NetworkError>>(result).error)
    }

    @Test
    fun getFlowerByIdUsesTheCacheAfterAListLoad() = runTest {
        val api = FakeFlowerListApi()
        val repository = FlowerListRepositoryImpl(api)
        repository.getFlowers()
        val result = repository.getFlowerById(2)
        assertEquals("Lily", assertIs<ResultNet.Success<bd.kmp.flowers.domain.model.FlowerModel>>(result).data.name)
        assertEquals(1, api.calls)
    }

    @Test
    fun getFlowerByIdFetchesWhenTheCacheIsEmpty() = runTest {
        // After process death the details screen is restored without the list.
        val api = FakeFlowerListApi()
        val result = FlowerListRepositoryImpl(api).getFlowerById(1)
        assertEquals("Rose", assertIs<ResultNet.Success<bd.kmp.flowers.domain.model.FlowerModel>>(result).data.name)
        assertEquals(1, api.calls)
    }

    @Test
    fun unknownIdIsNotFound() = runTest {
        val result = FlowerListRepositoryImpl(FakeFlowerListApi()).getFlowerById(99)
        assertIs<NetworkError.NotFound>(assertIs<ResultNet.Error<NetworkError>>(result).error)
    }

    @Test
    fun sourceCallsARelativePathSoTheUatPrefixIsKept() = runTest {
        var path = ""
        var option: String? = null
        val engine = MockEngine { request ->
            path = request.url.encodedPath
            option = request.url.parameters["option"]
            respond("""{"myJsonObject":[]}""", headers = headersOf(HttpHeaders.ContentType, "application/json"))
        }
        val client = createHttpClient(NetworkConfig("https://test.local/uat/", isDebug = false), engine = engine)
        FlowerListSource(client).getFlowers()
        assertEquals("/uat/api/demo/jsondemoapi.php", path)
        assertEquals("2", option)
    }
}
