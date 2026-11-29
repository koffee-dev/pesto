package pesto.ui.settings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import pesto.engine.Commands
import pesto.engine.EngineApi
import pesto.input.GestureConfig
import pesto.ui.editor.UiState
import pesto.ui.kit.FrescoText
import pesto.ui.kit.PillButton
import pesto.ui.kit.SegmentedControl
import pesto.ui.kit.Toggle
import pesto.ui.theme.Fresco

/** What the Experimental tab needs from the platform. */
class ExperimentalHost(
    /** A new file path for an input recording. */
    val recordingPath: () -> String,
    /** Writes the device report zip (and offers to share it); returns its path, or null on failure. */
    val exportReport: () -> String?,
)

/** Pressure presets as curve points (same as the engine's `PressurePreset`). */
val PressurePresets: List<Pair<String, List<Pair<Float, Float>>>> = listOf(
    "Light" to listOf(0f to 0f, 0.35f to 0.55f, 1f to 1f),
    "Medium" to listOf(0f to 0f, 1f to 1f),
    "Firm" to listOf(0f to 0f, 0.6f to 0.4f, 1f to 1f),
)

/** Settings > Experimental: the device-checkpoint tools. */
@Composable
fun ExperimentalTab(
    engine: EngineApi,
    ui: UiState,
    gestures: GestureConfig,
    onGestures: (GestureConfig) -> Unit,
    host: ExperimentalHost,
    modifier: Modifier = Modifier,
) {
    val x = ui.experimental
    Column(modifier.fillMaxWidth().padding(24.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
        FrescoText("Experimental", style = Fresco.type.title)
        FrescoText(
            "Tools for testing Pesto on a device. Reports stay on this device until you share them.",
            style = Fresco.type.secondary, maxLines = 3,
        )
        ToggleRow("Latency overlay", x.latencyOverlay) { x.latencyOverlay = it }
        ToggleRow("Draw with finger", gestures.fingerDrawing) { onGestures(gestures.copy(fingerDrawing = it)) }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            FrescoText("Pressure curve", style = Fresco.type.label)
            SegmentedControl(PressurePresets.map { it.first }, x.pressurePreset, { i ->
                x.pressurePreset = i
                engine.command(Commands.setPressureCurve(PressurePresets[i].second))
            }, Modifier.width(300.dp))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            PillButton(if (x.recording) "Stop recording" else "Start recording") {
                if (x.recording) engine.command(Commands.stopRecording(host.recordingPath()))
                else engine.command(Commands.startRecording())
                x.recording = !x.recording
            }
            PillButton("Export report") { x.lastReport = host.exportReport() ?: "Export failed" }
        }
        x.lastReport?.let { FrescoText("Report: $it", style = Fresco.type.secondary, maxLines = 2) }
    }
}

@Composable
private fun ToggleRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.width(360.dp).clickable(interactionSource = null, indication = null, role = Role.Switch) { onChange(!checked) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FrescoText(label, Modifier.weight(1f))
        Toggle(checked, onChange)
    }
}
