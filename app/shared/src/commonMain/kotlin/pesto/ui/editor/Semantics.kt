package pesto.ui.editor

import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics

/** Gives a non-image element an accessibility label (also how tests find it). */
fun Modifier.semanticsLabel(label: String): Modifier = semantics { contentDescription = label }
