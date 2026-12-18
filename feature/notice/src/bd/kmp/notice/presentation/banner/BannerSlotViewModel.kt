package bd.kmp.notice.presentation.banner

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.network.ResultNet
import bd.kmp.notice.domain.model.Banner
import bd.kmp.notice.domain.model.BannerLink
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.usecase.GetBannersUseCase
import bd.kmp.notice.domain.usecase.ReportBannerClickUseCase
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

data class BannerSlotState(val banners: List<Banner> = emptyList())

sealed interface BannerSlotEvents {
    data object Refresh : BannerSlotEvents
    data class Click(val banner: Banner) : BannerSlotEvents
}

sealed interface BannerSlotActions {
    data class Open(val link: BannerLink) : BannerSlotActions
}

interface BannerSlotContract {
    val state: StateFlow<BannerSlotState>
    val actions: Flow<BannerSlotActions>
    fun onEvent(event: BannerSlotEvents)
}

/** The banners of one [placement]. A failed refresh keeps what is shown; no banners, no slot. */
class BannerSlotViewModel(
    private val placement: BannerPlacement,
    private val getBanners: GetBannersUseCase,
    private val reportClick: ReportBannerClickUseCase,
) : BaseViewModel(), BannerSlotContract {

    private val _state = MutableStateFlow(BannerSlotState())
    override val state: StateFlow<BannerSlotState> = _state.asStateFlow()

    private val _actions = MutableSharedFlow<BannerSlotActions>(extraBufferCapacity = 1)
    override val actions: Flow<BannerSlotActions> = _actions

    init {
        onEvent(BannerSlotEvents.Refresh)
    }

    override fun onEvent(event: BannerSlotEvents) {
        when (event) {
            BannerSlotEvents.Refresh -> refresh()
            is BannerSlotEvents.Click -> click(event.banner)
        }
    }

    private fun refresh() {
        viewModelScope.launch {
            getBanners(placement).collect { result ->
                if (result is ResultNet.Success) _state.value = BannerSlotState(result.data)
            }
        }
    }

    private fun click(banner: Banner) {
        val link = banner.link ?: return
        _actions.tryEmit(BannerSlotActions.Open(link))
        viewModelScope.launch { reportClick(banner) }
    }
}
