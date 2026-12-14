package com.touhidapps.common.constants

/**
 * Static texts for the About pages. Replace every placeholder with your own
 * app's details before release. Translatable UI text belongs in `Strings`.
 */
object Const {

    /** Appended to `AppEnvironment.webUrl`, so UAT and PROD each open their own page. */
    const val PRIVACY_POLICY_PATH = "en/privacy?view=app"

    // TODO - list the libraries your app ships, with their licenses.
    val License = """
            Third party software licenses:

            [library name] - v1.0.0
            Link: https://github.com/example/library
            MIT License

            Copyright (c) Example 2026

            Permission is hereby granted, free of charge, to any person obtaining a copy
            of this software and associated documentation files (the "Software"), to deal
            in the Software without restriction, including without limitation the rights
            to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
            copies of the Software, and to permit persons to whom the Software is
            furnished to do so, subject to the following conditions:

            The above copyright notice and this permission notice shall be included in all
            copies or substantial portions of the Software.

            THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
            IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
            FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
            AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
            LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
            OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
            SOFTWARE.
        """.trimIndent()

    // TODO - describe what your app does with user data and where its content comes from.
    val Disclosure = """
            [Prominent Disclosure]

            Describe here what data the app collects, why, and where its content comes from.
            State clearly if the app is unofficial or not affiliated with any organisation.

            Contact: support@example.com
        """.trimIndent()

    // TODO - list the tools and services your app uses.
    val Tech = """
            A list of used technologies:
            1. Kotlin Multiplatform and Compose Multiplatform
            2. Ktor, Koin, Navigation 3, Room
            3. Bangla font: SolaimanLipi by omicronlab
        """.trimIndent()

    // TODO - your support contact.
    val ContactUs = """
            Please email us:
            Email: support@example.com
        """.trimIndent()

    // TODO - your disclaimer, or remove it from the About page.
    val Disclaimer = """
        Disclaimer: replace this text with your app's disclaimer.
    """.trimIndent()

    // TODO - your copyright holder.
    val Copyright = """
        Copyright © 2026 Your Company
    """.trimIndent()
}
