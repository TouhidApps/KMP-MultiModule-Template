package bd.kmp.common.config

/**
 * This install's random id (a UUID). It decides partial feature rollouts and
 * identifies the device to the server. It is not tied to the user.
 */
fun interface InstallationId {
    fun get(): String
}
