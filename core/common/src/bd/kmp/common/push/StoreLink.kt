package bd.kmp.common.push

/**
 * This app's page in its store, for an `app_update` push. Null where the
 * platform has no store page; the push then opens the notification list.
 */
fun interface StoreLink {
    fun url(): String?
}
