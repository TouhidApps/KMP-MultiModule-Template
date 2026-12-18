package bd.kmp.notification.domain

import bd.kmp.notification.domain.model.AppPage
import bd.kmp.notification.domain.model.PushAction
import bd.kmp.notification.domain.model.TappedPush
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * Turns a push's `type`, `target`, `params` and `url` into a [PushAction]
 * (docs/features/push.md). Only known pages, safe ids and plain https links
 * get through; everything else opens the notification list.
 */
object PushActions {

    private val SAFE_ID = Regex("^[A-Za-z0-9_-]{1,100}$")
    private val UUID = Regex("^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
    private const val MAX_URL = 500

    fun from(type: String?, target: String?, params: Map<String, String>, url: String?): PushAction = when (type) {
        "deeplink" -> page(target, params)
        "app_update" -> PushAction.UpdateApp
        "web_url" -> url?.takeIf(::isSafeWebLink)?.let(PushAction::OpenWeb) ?: PushAction.OpenList
        else -> PushAction.OpenList
    }

    /** The data keys of an FCM message; null when it has no push id of ours. */
    fun fromPushData(data: Map<String, String>): TappedPush? {
        val pushId = data["push_id"]?.takeIf { UUID.matches(it) } ?: return null
        val params = data["params"]?.let(::decodeParams)
        val action = if (params == null && data["params"] != null) {
            PushAction.OpenList
        } else {
            from(data["type"], data["target"], params.orEmpty(), data["url"])
        }
        return TappedPush(pushId, action)
    }

    private fun page(target: String?, params: Map<String, String>): PushAction {
        val page = AppPage.entries.firstOrNull { it.key == target } ?: return PushAction.OpenList
        if (!page.needsId) return PushAction.OpenPage(page)
        val id = params["id"]?.takeIf { SAFE_ID.matches(it) } ?: return PushAction.OpenList
        return PushAction.OpenPage(page, id)
    }

    private fun isSafeWebLink(url: String): Boolean {
        if (url.length > MAX_URL || !url.startsWith("https://")) return false
        if (url.any { it.isWhitespace() || it.isISOControl() }) return false
        val authority = url.removePrefix("https://").substringBefore('/').substringBefore('?').substringBefore('#')
        return authority.isNotEmpty() && '@' !in authority
    }

    /** `{"id":"42"}` → map of strings; null when it isn't such an object. */
    private fun decodeParams(text: String): Map<String, String>? = runCatching {
        (Json.parseToJsonElement(text) as JsonObject).mapValues { (_, value) -> (value as JsonPrimitive).content }
    }.getOrNull()
}
