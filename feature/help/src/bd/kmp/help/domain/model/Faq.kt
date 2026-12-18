package bd.kmp.help.domain.model

/** A question and its answer, in the backend's Markdown subset. */
data class Faq(val id: String, val question: String, val answerMd: String)
