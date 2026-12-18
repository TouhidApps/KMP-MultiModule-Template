package bd.kmp.auth.fake

import bd.kmp.common.config.RemoteConfig
import bd.kmp.common.config.RemoteConfigValues
import kotlinx.coroutines.flow.MutableStateFlow

class FakeRemoteConfig(values: RemoteConfigValues? = null) : RemoteConfig {
    override val values = MutableStateFlow(values)
}
