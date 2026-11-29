package pesto

import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import pesto.engine.PestoNative
import pesto.ui.App

fun main() = application {
    Window(onCloseRequest = ::exitApplication, title = "Pesto") {
        App(PestoNative.version())
    }
}
