package bd.kmp.common.config

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map

/**
 * Feature switches and public settings from `GET api/v1/app/config`
 * (docs/features/remote-config.md). Features read it and never parse JSON.
 */
interface RemoteConfig {
    /** The last good config, or null before the app has ever loaded one. */
    val values: StateFlow<RemoteConfigValues?>
}

fun RemoteConfig.isOn(switch: FeatureSwitch): Boolean = values.value.isOn(switch)

/** Emits the switch's answer now and again whenever it changes. */
fun RemoteConfig.observe(switch: FeatureSwitch): Flow<Boolean> =
    values.map { it.isOn(switch) }.distinctUntilChanged()
