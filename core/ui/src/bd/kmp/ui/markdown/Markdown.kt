package bd.kmp.ui.markdown

/** A run of text with one style. [link] is an `https:` or `mailto:` address. */
data class MdSpan(
    val text: String,
    val bold: Boolean = false,
    val italic: Boolean = false,
    val code: Boolean = false,
    val link: String? = null,
)

sealed interface MdBlock {
    data class Heading(val level: Int, val spans: List<MdSpan>) : MdBlock
    data class Paragraph(val spans: List<MdSpan>) : MdBlock
    data class Quote(val spans: List<MdSpan>) : MdBlock
    data class Bullets(val items: List<List<MdSpan>>) : MdBlock
    data class Numbered(val items: List<List<MdSpan>>) : MdBlock
    data class Code(val text: String) : MdBlock
    data object Rule : MdBlock
}

/**
 * The Markdown subset the backend allows in notices and pages: `##`/`###`
 * headings, paragraphs, `---`, quotes, lists, code blocks, bold, italic,
 * code and links. Links other than `https:` and `mailto:` stay plain text.
 */
object Markdown {

    private val BULLET = Regex("^[-*+]\\s+(.*)")
    private val NUMBERED = Regex("^\\d+[.)]\\s+(.*)")
    private val HEADING = Regex("^(#{1,6})\\s+(.*)")
    private val RULE = Regex("^(-{3,}|\\*{3,}|_{3,})$")
    private val LINK = Regex("^\\[([^\\]]+)]\\(((?:[^()\\s]|\\([^()\\s]*\\))+)\\)")
    private val SAFE_LINK = Regex("^(https://|mailto:)\\S+$", RegexOption.IGNORE_CASE)
    private const val FENCE = "```"

    fun parse(markdown: String): List<MdBlock> {
        val blocks = mutableListOf<MdBlock>()
        val lines = markdown.replace("\r\n", "\n").lines()
        var index = 0
        while (index < lines.size) {
            val line = lines[index].trim()
            when {
                line.isEmpty() -> index++
                line.startsWith(FENCE) -> index = readCode(lines, index + 1, blocks)
                RULE.matches(line) -> { blocks += MdBlock.Rule; index++ }
                HEADING.matches(line) -> { blocks += heading(line); index++ }
                BULLET.matches(line) -> index = readList(lines, index, BULLET, blocks) { MdBlock.Bullets(it) }
                NUMBERED.matches(line) -> index = readList(lines, index, NUMBERED, blocks) { MdBlock.Numbered(it) }
                line.startsWith(">") -> index = readParagraph(lines, index, blocks, quote = true)
                else -> index = readParagraph(lines, index, blocks, quote = false)
            }
        }
        return blocks
    }

    private fun heading(line: String): MdBlock {
        val match = HEADING.find(line) ?: return MdBlock.Paragraph(inline(line))
        val level = match.groupValues[1].length.coerceIn(2, 3)
        return MdBlock.Heading(level, inline(match.groupValues[2]))
    }

    private fun readCode(lines: List<String>, start: Int, blocks: MutableList<MdBlock>): Int {
        var end = start
        while (end < lines.size && !lines[end].trim().startsWith(FENCE)) end++
        blocks += MdBlock.Code(lines.subList(start, end).joinToString("\n"))
        return end + 1
    }

    private fun readList(
        lines: List<String>,
        start: Int,
        marker: Regex,
        blocks: MutableList<MdBlock>,
        make: (List<List<MdSpan>>) -> MdBlock,
    ): Int {
        val items = mutableListOf<List<MdSpan>>()
        var index = start
        while (index < lines.size) {
            val match = marker.find(lines[index].trim()) ?: break
            items += inline(match.groupValues[1])
            index++
        }
        blocks += make(items)
        return index
    }

    private fun readParagraph(lines: List<String>, start: Int, blocks: MutableList<MdBlock>, quote: Boolean): Int {
        val parts = mutableListOf<String>()
        var index = start
        while (index < lines.size) {
            val line = lines[index].trim()
            val continues = if (quote) line.startsWith(">") else line.isNotEmpty() && !startsBlock(line)
            if (!continues) break
            parts += if (quote) line.removePrefix(">").trim() else line
            index++
        }
        val spans = inline(parts.joinToString(" "))
        blocks += if (quote) MdBlock.Quote(spans) else MdBlock.Paragraph(spans)
        return index
    }

    private fun startsBlock(line: String): Boolean =
        line.startsWith(FENCE) || line.startsWith(">") || RULE.matches(line) ||
            HEADING.matches(line) || BULLET.matches(line) || NUMBERED.matches(line)

    /** The text without marks, blocks joined by spaces: for previews. */
    fun plainText(markdown: String): String = parse(markdown).joinToString(" ") { block ->
        when (block) {
            is MdBlock.Heading -> block.spans.text()
            is MdBlock.Paragraph -> block.spans.text()
            is MdBlock.Quote -> block.spans.text()
            is MdBlock.Bullets -> block.items.joinToString(" ") { it.text() }
            is MdBlock.Numbered -> block.items.joinToString(" ") { it.text() }
            is MdBlock.Code -> block.text
            MdBlock.Rule -> ""
        }
    }.replace(Regex("\\s+"), " ").trim()

    private fun List<MdSpan>.text() = joinToString("") { it.text }

    /** Bold, italic, code and links in one line of text. */
    fun inline(text: String): List<MdSpan> {
        val spans = mutableListOf<MdSpan>()
        val plain = StringBuilder()
        fun flush() {
            if (plain.isNotEmpty()) spans += MdSpan(plain.toString())
            plain.clear()
        }
        var index = 0
        while (index < text.length) {
            val marked = marked(text, index)
            if (marked == null) {
                plain.append(text[index])
                index++
                continue
            }
            val (span, next) = marked
            if (span.bold || span.italic || span.code || span.link != null) {
                flush()
                spans += span
            } else {
                plain.append(span.text)
            }
            index = next
        }
        flush()
        return spans
    }

    /** The styled span starting at [start], with the index after it, or null for plain text. */
    private fun marked(text: String, start: Int): Pair<MdSpan, Int>? {
        val rest = text.substring(start)
        return when {
            rest.startsWith("**") -> closed(text, start, "**")?.let { (inner, end) -> MdSpan(inner, bold = true) to end }
            rest.startsWith("`") -> closed(text, start, "`")?.let { (inner, end) -> MdSpan(inner, code = true) to end }
            rest.startsWith("*") -> closed(text, start, "*")?.let { (inner, end) -> MdSpan(inner, italic = true) to end }
            rest.startsWith("[") -> LINK.find(rest)?.let { match ->
                val label = match.groupValues[1]
                val url = match.groupValues[2]
                val span = if (SAFE_LINK.matches(url)) MdSpan(label, link = url) else MdSpan(label)
                span to start + match.value.length
            }
            else -> null
        }
    }

    /** The text between [mark] at [start] and the next [mark], if it closes and isn't empty or spaced. */
    private fun closed(text: String, start: Int, mark: String): Pair<String, Int>? {
        val from = start + mark.length
        val end = text.indexOf(mark, from)
        if (end <= from) return null
        val inner = text.substring(from, end)
        if (inner.first().isWhitespace() || inner.last().isWhitespace()) return null
        return inner to end + mark.length
    }
}
