package pesto.ui.kit

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import pesto.ui.icons.FrescoIcons
import pesto.ui.theme.Fresco
import kotlin.math.abs

/** Spectrum-style switch. */
@Composable
fun Toggle(checked: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier = Modifier) {
    val c = Fresco.colors
    Box(
        modifier.size(26.dp, 14.dp).clip(CircleShape)
            .background(if (checked) c.accent else c.chip)
            .toggleable(checked, interactionSource = null, indication = null, role = Role.Switch, onValueChange = onChange),
        contentAlignment = if (checked) Alignment.CenterEnd else Alignment.CenterStart,
    ) {
        Box(Modifier.padding(2.dp).size(10.dp).clip(CircleShape).background(Color.White))
    }
}

/**
 * Tool-options well. Vertical drag adjusts the value ([dpPerUnit] dp of travel per unit, up = more);
 * a tap without drag calls [onOpen] (the slider popover).
 */
@Composable
fun Well(
    valueText: String,
    icon: ImageVector?,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    onChange: (Float) -> Unit,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
    dpPerUnit: Float = 2f,
    preview: (@Composable () -> Unit)? = null,
) {
    val c = Fresco.colors
    val current by rememberUpdatedState(value)
    val change by rememberUpdatedState(onChange)
    val open by rememberUpdatedState(onOpen)
    val slop = LocalViewConfiguration.current.touchSlop
    val shape = RoundedCornerShape(3.dp)
    Box(
        modifier.size(30.dp).clip(shape).border(1.dp, c.chip, shape)
            .semantics(mergeDescendants = true) { role = Role.Button; onClick { open(); true } }
            .pointerInput(range, dpPerUnit) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val start = current
                    var dy = 0f
                    var dragging = false
                    while (true) {
                        val ev = awaitPointerEvent()
                        val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                        if (!ch.pressed) break
                        dy += ch.positionChange().y
                        if (!dragging && abs(dy) > slop) dragging = true
                        if (dragging) {
                            ch.consume()
                            change((start - dy.toDp().value / dpPerUnit).coerceIn(range))
                        }
                    }
                    if (!dragging) open()
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        when {
            preview != null -> preview()
            icon != null && valueText.isEmpty() -> FrescoIcon(icon, null)
            icon != null -> Column(horizontalAlignment = Alignment.CenterHorizontally) {
                FrescoText(valueText, style = Fresco.type.secondary, color = c.text)
                FrescoIcon(icon, null, size = 12.dp)
            }
            else -> FrescoText(valueText, style = Fresco.type.value, color = c.textDim)
        }
    }
}

/** Fresco dropdown field (`#2F2F2F`); options for which [enabled] is false are shown dimmed. */
@Composable
fun Dropdown(
    options: List<String>,
    selected: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
    enabled: (Int) -> Boolean = { true },
) {
    val c = Fresco.colors
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        Row(
            Modifier.fillMaxWidth().height(32.dp).clip(PanelShape).background(c.field).border(1.dp, c.panelBorder, PanelShape)
                .clickable(interactionSource = null, indication = null, role = Role.DropdownList) { open = true }
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FrescoText(options.getOrElse(selected) { "" }, Modifier.weight(1f))
            FrescoIcon(FrescoIcons.ChevronDown, null, size = 14.dp)
        }
        if (open) {
            Popup(offset = IntOffset(0, 34), onDismissRequest = { open = false }, properties = PopupProperties(focusable = true)) {
                Column(Modifier.widthIn(min = 160.dp).frescoSurface().padding(vertical = 4.dp)) {
                    options.forEachIndexed { i, label ->
                        val on = enabled(i)
                        Box(
                            Modifier.fillMaxWidth().height(32.dp)
                                .clickable(enabled = on, interactionSource = null, indication = null) { open = false; onSelect(i) }
                                .padding(horizontal = 12.dp).alpha(if (on) 1f else 0.4f),
                            contentAlignment = Alignment.CenterStart,
                        ) { FrescoText(label, color = if (i == selected) c.accent else Color.Unspecified) }
                    }
                }
            }
        }
    }
}

/** Row of mutually exclusive choices. */
@Composable
fun SegmentedControl(items: List<String>, selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    val c = Fresco.colors
    Row(modifier.height(28.dp).clip(PanelShape).border(1.dp, c.panelBorder, PanelShape)) {
        items.forEachIndexed { i, label ->
            Box(
                Modifier.weight(1f).fillMaxHeight().background(if (i == selected) c.chip else Color.Transparent)
                    .clickable(interactionSource = null, indication = null, role = Role.Tab) { onSelect(i) },
                contentAlignment = Alignment.Center,
            ) { FrescoText(label, style = Fresco.type.label, color = if (i == selected) c.text else c.textDim) }
        }
    }
}

/** Collapsible section with a title row and optional trailing controls. */
@Composable
fun Accordion(
    title: String,
    expanded: Boolean,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier,
    trailing: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(modifier.fillMaxWidth()) {
        Row(
            Modifier.fillMaxWidth().height(40.dp)
                .clickable(interactionSource = null, indication = null, role = Role.Button, onClick = onToggle)
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FrescoIcon(if (expanded) FrescoIcons.ChevronDown else FrescoIcons.Chevron, null, size = 12.dp)
            Spacer(Modifier.width(8.dp))
            FrescoText(title, Modifier.weight(1f), style = Fresco.type.row.copy(fontWeight = FontWeight.SemiBold))
            trailing?.invoke()
        }
        if (expanded) Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), content = content)
    }
}

/** Fresco's rounded text button: blue fill when [primary], outlined otherwise. */
@Composable
fun PillButton(label: String, modifier: Modifier = Modifier, primary: Boolean = false, enabled: Boolean = true, onClick: () -> Unit) {
    val c = Fresco.colors
    Box(
        modifier.height(32.dp).clip(CircleShape)
            .background(if (primary) c.accent else Color.Transparent)
            .border(if (primary) 0.dp else 1.5.dp, c.icon, CircleShape)
            .clickable(enabled = enabled, interactionSource = null, indication = null, role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp).alpha(if (enabled) 1f else 0.4f),
        contentAlignment = Alignment.Center,
    ) { FrescoText(label, style = Fresco.type.row.copy(fontWeight = FontWeight.SemiBold), color = if (primary) Color.White else c.text) }
}
