package bd.kmp.notice.domain.model

/** Where a banner shows, with its picture's width / height. */
enum class BannerPlacement(val apiValue: String, val aspectRatio: Float) {
    HomeTop("home_top", 1200f / 500f),
    HomeFeed("home_feed", 1200f / 630f),
    More("more", 1200f / 300f),
}

sealed interface BannerLink {
    /** An `https://` page, opened in the browser. */
    data class Web(val url: String) : BannerLink

    /** An app screen, such as `settings` or `notices/<id>`. */
    data class Screen(val path: String) : BannerLink
}

/** A promo picture. [title] is its alt text; [link] null means it isn't clickable. */
data class Banner(
    val id: String,
    val placement: BannerPlacement,
    val title: String,
    val imageUrl: String,
    val link: BannerLink?,
)
