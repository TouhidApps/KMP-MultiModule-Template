package bd.kmp.network.cache

import bd.kmp.network.HttpStatusException
import io.ktor.client.HttpClient
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode

/** The answer to a GET that may carry `If-None-Match`. */
sealed interface HttpFetch {
    /** The envelope as text, so it can be saved as is. */
    data class Fresh(val body: String, val etag: String?) : HttpFetch

    /** `304`: the saved answer for that tag is still current. */
    data object NotModified : HttpFetch
}

/** GETs [path] (relative, so a UAT build keeps its /uat/ prefix), sending [etag] when there is one. */
suspend fun HttpClient.fetch(path: String, etag: String?, block: HttpRequestBuilder.() -> Unit = {}): HttpFetch {
    val response = try {
        get(path) {
            block()
            etag?.let { header(HttpHeaders.IfNoneMatch, it) }
        }
    } catch (e: HttpStatusException) {
        // The shared client treats every non-2xx answer as an error.
        if (e.code == HttpStatusCode.NotModified.value) return HttpFetch.NotModified
        throw e
    }
    if (response.status == HttpStatusCode.NotModified) return HttpFetch.NotModified
    return HttpFetch.Fresh(body = response.bodyAsText(), etag = response.headers[HttpHeaders.ETag])
}
