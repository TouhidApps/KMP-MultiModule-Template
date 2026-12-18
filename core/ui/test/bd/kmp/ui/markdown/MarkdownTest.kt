package bd.kmp.ui.markdown

import kotlin.test.Test
import kotlin.test.assertEquals

class MarkdownTest {

    private fun text(value: String) = MdSpan(value)

    @Test
    fun splitsHeadingsParagraphsRulesAndQuotes() {
        val blocks = Markdown.parse("## Title\n\nFirst line\nsame paragraph.\n\n---\n\n> Quoted\n\n### Small")
        assertEquals(
            listOf(
                MdBlock.Heading(2, listOf(text("Title"))),
                MdBlock.Paragraph(listOf(text("First line same paragraph."))),
                MdBlock.Rule,
                MdBlock.Quote(listOf(text("Quoted"))),
                MdBlock.Heading(3, listOf(text("Small"))),
            ),
            blocks,
        )
    }

    @Test
    fun readsBulletAndNumberedLists() {
        val blocks = Markdown.parse("- one\n* two\n\n1. first\n2. second")
        assertEquals(
            listOf(
                MdBlock.Bullets(listOf(listOf(text("one")), listOf(text("two")))),
                MdBlock.Numbered(listOf(listOf(text("first")), listOf(text("second")))),
            ),
            blocks,
        )
    }

    @Test
    fun keepsCodeBlocksAsTheyAre() {
        val blocks = Markdown.parse("```\nval x = **1**\n```")
        assertEquals(listOf(MdBlock.Code("val x = **1**")), blocks)
    }

    @Test
    fun readsBoldItalicCodeAndLinks() {
        val spans = Markdown.inline("We **fixed** it, *mostly*: see `log` and [status](https://example.com/s).")
        assertEquals(
            listOf(
                text("We "),
                MdSpan("fixed", bold = true),
                text(" it, "),
                MdSpan("mostly", italic = true),
                text(": see "),
                MdSpan("log", code = true),
                text(" and "),
                MdSpan("status", link = "https://example.com/s"),
                text("."),
            ),
            spans,
        )
    }

    @Test
    fun opensOnlyHttpsAndMailtoLinks() {
        assertEquals(listOf(MdSpan("mail", link = "mailto:help@example.com")), Markdown.inline("[mail](mailto:help@example.com)"))
        assertEquals(listOf(text("bad")), Markdown.inline("[bad](javascript:alert(1))"))
        assertEquals(listOf(text("page")), Markdown.inline("[page](/about)"))
        assertEquals(listOf(text("plain")), Markdown.inline("[plain](http://example.com)"))
    }

    @Test
    fun leavesUnclosedMarksAsText() {
        assertEquals(listOf(text("2 * 3 and **open")), Markdown.inline("2 * 3 and **open"))
    }

    @Test
    fun plainTextDropsTheMarks() {
        assertEquals(
            "Slow payments We are on it. one two",
            Markdown.plainText("## Slow payments\n\nWe are on it.\n\n---\n\n- one\n- two"),
        )
        assertEquals("We are on it. See status.", Markdown.plainText("We are **on it**. See [status](https://example.com)."))
    }
}
