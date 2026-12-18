package bd.kmp.network.device

import bd.kmp.network.ApiEnvelope
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.http.ContentType
import io.ktor.http.contentType

/** Relative (no leading "/") so a UAT build calls /uat/api/v1/devices. */
internal const val DEVICES_PATH = "api/v1/devices"

interface DeviceApi {
    suspend fun checkIn(body: DeviceCheckInDto): ApiEnvelope<DeviceDto>
}

/** Uses the app's client, so a signed-in user's token goes along and links the device. */
class DeviceSource(private val http: HttpClient) : DeviceApi {
    override suspend fun checkIn(body: DeviceCheckInDto): ApiEnvelope<DeviceDto> =
        http.post(DEVICES_PATH) {
            contentType(ContentType.Application.Json)
            setBody(body)
        }.body()
}
