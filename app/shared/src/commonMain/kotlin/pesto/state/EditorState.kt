package pesto.state

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import pesto.engine.BrushInfo
import pesto.engine.Commands
import pesto.engine.EngineApi
import pesto.engine.EngineEvent
import pesto.engine.LayerInfo
import pesto.engine.MotionInfo
import pesto.engine.props
import pesto.platform.MemorySettingsStore
import pesto.platform.SettingsStore
import pesto.platform.getList
import pesto.platform.putList
import kotlin.math.abs
import kotlin.jvm.JvmName
import kotlin.math.floor

enum class Tool { Brush, Eraser }

/** Colour as the colour panel edits it: hue 0..360, saturation/value/alpha 0..1. */
data class Hsva(val h: Float, val s: Float, val v: Float, val a: Float) {
    /** sRGB-encoded RGB, 0..1. */
    fun rgb(): Triple<Float, Float, Float> {
        val c = v * s
        val hp = (h.mod(360f)) / 60f
        val x = c * (1 - abs(hp.mod(2f) - 1))
        val (r, g, b) = when (floor(hp).toInt()) {
            0 -> Triple(c, x, 0f)
            1 -> Triple(x, c, 0f)
            2 -> Triple(0f, c, x)
            3 -> Triple(0f, x, c)
            4 -> Triple(x, 0f, c)
            else -> Triple(c, 0f, x)
        }
        val m = v - c
        return Triple(r + m, g + m, b + m)
    }
}

/** HSV of sRGB-encoded r, g, b (0..1). */
fun hsvaOf(r: Float, g: Float, b: Float, a: Float): Hsva {
    val max = maxOf(r, g, b)
    val min = minOf(r, g, b)
    val d = max - min
    val h = when {
        d == 0f -> 0f
        max == r -> 60f * (((g - b) / d).mod(6f))
        max == g -> 60f * ((b - r) / d + 2f)
        else -> 60f * ((r - g) / d + 4f)
    }
    return Hsva(h, if (max == 0f) 0f else d / max, max, a)
}

/** Eyedropper loupe: where the finger/pen is (canvas-host px) and the colours it compares. */
data class Loupe(val x: Float, val y: Float, val previous: Hsva, val current: Hsva)

/** Slider values for one brush; each brush remembers its own (like Fresco). */
data class BrushSettings(val size: Float, val flow: Float, val opacity: Float, val smoothing: Float)

/** Editor UI state, fed by engine events; user actions become engine commands. */
class EditorState(
    private val engine: EngineApi,
    private val haptics: () -> Unit = pesto.platform.Haptics::tick,
    private val store: SettingsStore = MemorySettingsStore(),
) {
    /** Brushes starred in the Brushes panel. */
    var favoriteBrushes by mutableStateOf(store.getList(KEY_FAVORITES).toSet())
        private set
    /** Last used brushes, most recent first (Fresco keeps 10). */
    var recentBrushes by mutableStateOf(store.getList(KEY_RECENTS))
        private set
    /** Brush categories hidden with Manage brushes. */
    var hiddenCategories by mutableStateOf(store.getList(KEY_HIDDEN).toSet())
        private set
    private val requestedPreviews = HashSet<String>()
    /** Each brush's preset as first loaded from the library (Brush settings reset). */
    private var originalPresets by mutableStateOf<Map<String, kotlinx.serialization.json.JsonObject>>(emptyMap())
    /** Brush settings "Try this brush" pad (PNG). */
    var padImage by mutableStateOf<ByteArray?>(null)
        private set
    /** Stylus pressure curve control points (x, y in 0..1). */
    var pressureCurve by mutableStateOf(loadCurve())
        private set
    init {
        // A saved custom pressure curve applies from the start.
        if (pressureCurve != listOf(0f to 0f, 1f to 1f)) engine.command(Commands.setPressureCurve(pressureCurve))
    }

    /** Fresco's Touch Shortcut; its action is read when a stroke starts. */
    val shortcut = TouchShortcutState(haptics)
    /** True between [beginStroke] and [endStroke]; brush changes wait for the next stroke. */
    var strokeActive = false
        private set
    private var sentBrush: Pair<String, BrushSettings>? = null
    private var sentEraser: Boolean? = null
    var brushes by mutableStateOf<List<BrushInfo>>(emptyList())
        private set
    var tool by mutableStateOf(Tool.Brush)
        private set
    /** Tool selected in the left column (the engine-facing [tool] follows it). */
    var frescoTool by mutableStateOf(FrescoTool.PixelBrush)
        private set
    /** True once the document has changes that are not saved yet. */
    var unsaved by mutableStateOf(false)
        private set
    /** View zoom for the top-bar chip. */
    var zoomPercent by mutableStateOf(100)
    /** Pen/mouse hover point over the canvas in canvas-host px (null = not hovering). */
    var hover by mutableStateOf<Pair<Float, Float>?>(null)
    var brushId by mutableStateOf("")
        private set
    var eraserId by mutableStateOf("")
        private set
    /** The Vector brushes tool remembers its own brush (pixel and vector libraries are separate). */
    var vectorBrushId by mutableStateOf("")
        private set
    private val settings = mutableStateMapOf<String, BrushSettings>()
    var color by mutableStateOf(Hsva(0f, 0f, 0f, 1f))
        @JvmName("setColorState") private set
    var layers by mutableStateOf<List<LayerInfo>>(emptyList())
        private set
    var activeLayer by mutableStateOf(0L)
        private set
    /** "Pixels" or "Mask": what strokes paint on the active layer. */
    var editTarget by mutableStateOf("Pixels")
        private set
    /** Layers panel "Select multiple" mode and its selection. */
    var selectMultiple by mutableStateOf(false)
        private set
    var selectedLayers by mutableStateOf<Set<Long>>(emptySet())
        private set
    /** A layer was copied or cut this session (Paste from clipboard is available). */
    var hasLayerClipboard by mutableStateOf(false)
        private set
    /** Paper (background layer) colour. */
    var paperColor by mutableStateOf(Hsva(0f, 0f, 1f, 1f))
        private set
    /** Motion frames/playback/onion-skin state (null until the document has been switched to Motion). */
    var motion by mutableStateOf<MotionInfo?>(null)
        private set
    val motionEnabled: Boolean get() = motion?.enabled == true
    var canUndo by mutableStateOf(false)
        private set
    var canRedo by mutableStateOf(false)
        private set
    var documentSize by mutableStateOf(0 to 0)
        private set
    var documentPath by mutableStateOf("")
        private set
    /** Short message shown over the canvas (null = none). */
    var toast by mutableStateOf<String?>(null)
    var thumbnails by mutableStateOf<Map<Long, ByteArray>>(emptyMap())
        private set
    /** Brush card stroke previews (PNG) by brush id. */
    var brushPreviews by mutableStateOf<Map<String, ByteArray>>(emptyMap())
        private set
    var lastFrameStats by mutableStateOf<EngineEvent.FrameStats?>(null)
        private set
    /** Every frame's timing, for the latency overlay and the device report. */
    val frameStats = pesto.debug.FrameStatsWindow(windowMs = 2000)
    /** Eyedropper loupe while picking (null = not picking). */
    var loupe by mutableStateOf<Loupe?>(null)
        private set
    private var pickedAny = false
    /** Most recent colours first (Fresco keeps 18). */
    var recentColors by mutableStateOf<List<Hsva>>(emptyList())
        private set
    /** The canvas view (zoom, pan, rotation) for on-canvas overlays. */
    var view by mutableStateOf(pesto.input.ViewTransform())
    /** Move & transform box in progress (null when none). */
    var transform by mutableStateOf<TransformSession?>(null)
        private set
    /** Bumped on every transform change (the session's matrix is not snapshot state). */
    var transformVersion by mutableStateOf(0)
        private set
    /** Selection tool: the shape strokes draw, how it combines, and the shape in progress. */
    var selectionKind by mutableStateOf(SelectionKind.Lasso)
    var selectionCombine by mutableStateOf(SelectionCombine.Replace)
    /** Magic wand: colour tolerance in percent, and whether it samples the visible artwork. */
    var wandTolerance by mutableStateOf(30f)
    var wandAllLayers by mutableStateOf(false)
    var selectionDraft by mutableStateOf<SelectionDraft?>(null)
        private set
    /** Bumped while a selection shape is drawn (the draft's points are not snapshot state). */
    var selectionDraftVersion by mutableStateOf(0)
        private set
    /** The selection's outline for the marching ants (empty = nothing selected). */
    var selectionOutline by mutableStateOf<List<List<Pair<Float, Float>>>>(emptyList())
        private set
    val hasSelection: Boolean get() = selectionOutline.isNotEmpty()
    val selectionMode: Boolean get() = frescoTool == FrescoTool.Selection
    private var lastToolPoint: Pair<Float, Float>? = null
    /** The Move & transform tool is selected: strokes drive the transform box. */
    val transformMode: Boolean get() = frescoTool == FrescoTool.MoveTransform
    /** Layer the last Begin was refused for (empty or a group); not retried until it changes. */
    private var transformRefused: Long? = null
    /** A Begin was sent and its answer has not arrived yet. */
    private var transformPending = false
    /** Eyedropper tool: strokes pick colours instead of painting. */
    val pickMode: Boolean get() = frescoTool == FrescoTool.Eyedropper
    /** Preset being edited in the brush lab. */
    var brushPreset by mutableStateOf<kotlinx.serialization.json.JsonObject?>(null)

    val activeBrushId: String get() = when {
        tool == Tool.Eraser -> eraserId
        frescoTool == FrescoTool.VectorBrush -> vectorBrushId
        else -> brushId
    }

    val current: BrushSettings
        get() = settings[activeBrushId] ?: brushes.firstOrNull { it.id == activeBrushId }?.defaults() ?: BrushSettings(12f, 1f, 1f, 30f)

    private fun BrushInfo.defaults() = BrushSettings(defaultSize, defaultFlow, defaultOpacity, defaultSmoothing)

    private fun isEraser(b: BrushInfo) = b.category == "Erasers"

    fun onEvent(e: EngineEvent) {
        when (e) {
            is EngineEvent.Brushes -> {
                brushes = e.brushes
                if (brushes.none { it.id == brushId && !it.vector }) brushId = brushes.firstOrNull { !isEraser(it) && !it.vector }?.id ?: ""
                if (brushes.none { it.id == vectorBrushId && it.vector }) vectorBrushId = brushes.firstOrNull { it.vector }?.id ?: ""
                if (brushes.none { it.id == eraserId }) eraserId = brushes.firstOrNull(::isEraser)?.id ?: brushId
                sendBrush()
            }
            is EngineEvent.Selection -> selectionOutline = if (e.active) e.outline else emptyList()
            is EngineEvent.Transform -> {
                val wasActive = transform != null
                transformPending = false
                if (e.active && e.bounds.size == 4) {
                    transform = TransformSession(e.bounds[0], e.bounds[1], e.bounds[2], e.bounds[3])
                    transformRefused = null
                } else {
                    if (transform == null && transformMode) transformRefused = activeLayer
                    transform = null
                    // Done, undo or another edit applied the box: keep the tool boxing the layer.
                    if (wasActive && transformMode) beginTransform()
                }
                transformVersion++
            }
            is EngineEvent.LayersChanged -> {
                val activeBefore = activeLayer
                layers = e.layers
                activeLayer = e.active
                editTarget = e.editTarget
                selectedLayers = selectedLayers.filter { id -> e.layers.any { it.id == id } }.toSet()
                // Selecting another layer applies the box (the engine commits it); the tool then
                // starts a new box on the newly active layer.
                if (activeBefore != e.active) transformRefused = null
                if (transformMode && transform == null && transformRefused != e.active) beginTransform()
            }
            is EngineEvent.Motion -> {
                val before = motion
                motion = e.info
                if (before?.frames != e.info.frames) {
                    requestFrameThumbnails()
                } else if (before.current != e.info.current && !e.info.playing) {
                    // The frame just left may have been drawn on since its last thumbnail.
                    engine.command(Commands.requestFrameThumbnail(before.current, FRAME_THUMB_PX))
                }
            }
            is EngineEvent.DocumentInfo -> if (e.background.size == 4) {
                paperColor = hsvaOf(e.background[0], e.background[1], e.background[2], e.background[3])
            }
            is EngineEvent.UndoState -> {
                if (motionEnabled) frameThumbVersion++
                canUndo = e.canUndo
                canRedo = e.canRedo
                unsaved = unsaved || e.canUndo || e.canRedo
            }
            is EngineEvent.DocumentOpened -> {
                unsaved = false
                documentSize = e.width to e.height
                documentPath = e.path
                thumbnails = emptyMap()
            }
            is EngineEvent.StrokeRejected -> toast = when (e.reason) {
                "Hidden" -> "This layer is hidden"
                "Locked" -> "This layer is locked"
                else -> "Can't paint on this layer"
            }
            is EngineEvent.Thumbnail -> thumbnails = thumbnails + (e.layer to e.png)
            is EngineEvent.BrushPreview -> brushPreviews = brushPreviews + (e.id to e.png)
            is EngineEvent.Error -> toast = e.message
            is EngineEvent.Recovered -> toast = "Recovered ${e.entries} unsaved change${if (e.entries == 1) "" else "s"}"
            is EngineEvent.FrameStats -> {
                lastFrameStats = e
                frameStats.add(clockMs(), e.inputToPresentMs, e.frameMs)
            }
            is EngineEvent.BrushPreset -> {
                val id = (e.json["id"] as? kotlinx.serialization.json.JsonPrimitive)?.content.orEmpty()
                if (id !in originalPresets) originalPresets = originalPresets + (id to e.json)
                brushPreset = e.json
            }
            is EngineEvent.PadImage -> padImage = e.png
            is EngineEvent.ColorPicked -> {
                val l = loupe ?: return
                if (e.rgba.size < 4 || e.rgba[3] <= 0f) return
                val c = hsvaOf(e.rgba[0], e.rgba[1], e.rgba[2], 1f)
                setColor(c)
                pickedAny = true
                loupe = l.copy(current = c)
            }
            is EngineEvent.Saved -> unsaved = false
            is EngineEvent.Exported -> {}
        }
    }

    private val shortcutTool: FrescoTool get() = frescoTool

    /** Brush tool with the Touch Shortcut held (or locked): erase with the current brush. */
    private val shortcutErases: Boolean
        get() = shortcutAction(shortcutTool, shortcut.mode) == ShortcutAction.EraseWithBrush

    /**
     * Sends the effective brush and eraser flag, unless a stroke is in progress: the engine keeps a
     * stroke's brush fixed, and changes made mid-stroke take effect at the next [beginStroke].
     */
    private fun sendBrush() {
        if (strokeActive) return
        val id = activeBrushId
        val s = current
        if (sentBrush != (id to s)) {
            engine.command(Commands.setBrush(id, s.size, s.flow, s.opacity, s.smoothing))
            sentBrush = id to s
        }
        val eraser = tool == Tool.Eraser || shortcutErases
        if (sentEraser != eraser) {
            engine.command(Commands.setEraser(eraser))
            sentEraser = eraser
        }
    }

    /** A stroke is starting: resolve the tool, brush and Touch Shortcut state for it. */
    fun beginStroke() {
        strokeActive = false
        sendBrush()
        strokeActive = true
    }

    fun endStroke() {
        strokeActive = false
        if (motionEnabled) frameThumbVersion++
    }

    fun selectTool(t: Tool) {
        if (transformMode) commitTransform()
        tool = t
        frescoTool = if (t == Tool.Eraser) FrescoTool.Eraser else FrescoTool.PixelBrush
        sendBrush()
    }

    /**
     * Selects a left-column tool. Returns false (and changes nothing) for tools whose engine feature
     * is not built yet; the UI then shows Fresco's "arrives later" toast.
     */
    fun selectFrescoTool(t: FrescoTool): Boolean {
        if (!t.built) return false
        if (transformMode && t != FrescoTool.MoveTransform && t != FrescoTool.Color) commitTransform()
        if (t != FrescoTool.Selection) cancelSelectionDraft()
        when (t) {
            FrescoTool.MoveTransform -> {
                frescoTool = t
                transformRefused = null
                if (transform == null) beginTransform()
            }
            FrescoTool.PixelBrush -> selectTool(Tool.Brush)
            FrescoTool.VectorBrush -> {
                tool = Tool.Brush
                // Same brush tool, its own brush slot (the last vector brush used).
                frescoTool = FrescoTool.VectorBrush
                sendBrush()
            }
            FrescoTool.Eraser -> selectTool(Tool.Eraser)
            FrescoTool.Color -> {}
            else -> frescoTool = t
        }
        return true
    }

    /** The brush selected for the current tool, as the brushes panel shows it. */
    val activeBrush: BrushInfo? get() = brushes.firstOrNull { it.id == activeBrushId }

    private val activeLayerInfo: LayerInfo? get() = layers.firstOrNull { it.id == activeLayer }

    /** Fresco's Paint Inside: painting is limited to the active layer's existing pixels (alpha lock). */
    val paintInside: Boolean get() = activeLayerInfo?.alphaLock == true

    /** Toggles Paint Inside and returns the new value. */
    fun togglePaintInside(): Boolean {
        val on = !paintInside
        activeLayerInfo?.let { engine.command(Commands.setLayerProps(it.id, it.props().copy(alphaLock = on))) }
        return on
    }

    /** Selects a brush for the current tool (an eraser brush while erasing, a paint brush otherwise). */
    fun selectBrush(id: String) {
        when {
            tool == Tool.Eraser -> eraserId = id
            frescoTool == FrescoTool.VectorBrush -> vectorBrushId = id
            else -> brushId = id
        }
        recentBrushes = (listOf(id) + recentBrushes.filter { it != id }).take(MAX_RECENT_BRUSHES)
        store.putList(KEY_RECENTS, recentBrushes)
        sendBrush()
    }

    fun toggleFavorite(id: String) {
        favoriteBrushes = if (id in favoriteBrushes) favoriteBrushes - id else favoriteBrushes + id
        store.putList(KEY_FAVORITES, favoriteBrushes)
    }

    /** Shows or hides a category; the last visible one of [all] cannot be hidden. */
    fun setCategoryVisible(category: String, visible: Boolean, all: Collection<String>) {
        val next = if (visible) hiddenCategories - category else hiddenCategories + category
        if (all.all { it in next }) return
        hiddenCategories = next
        store.putList(KEY_HIDDEN, hiddenCategories)
    }

    /** Asks the engine once per brush for its card preview (light stroke for the dark panel). */
    fun requestBrushPreview(id: String) {
        if (!requestedPreviews.add(id)) return
        val size = brushes.firstOrNull { it.id == id }?.defaultSize?.coerceIn(10f, 28f) ?: 14f
        engine.command(Commands.renderBrushPreview(id, PREVIEW_W, PREVIEW_H, size, 0.9f, 0.9f, 0.9f, 1f))
    }

    fun importBrushes(path: String) = engine.command(Commands.importBrushes(path))

    /** Brush settings: loads the active brush's full preset ([brushPreset]). */
    fun requestActivePreset() = engine.command(Commands.requestBrushPreset(activeBrushId))

    /** Applies an edit to the active preset; the engine uses it from the next stroke. */
    fun editPreset(change: (kotlinx.serialization.json.JsonObject) -> kotlinx.serialization.json.JsonObject) {
        val current = brushPreset ?: return
        val next = change(current)
        brushPreset = next
        engine.command(Commands.upsertBrush(next))
        val id = (next["id"] as? kotlinx.serialization.json.JsonPrimitive)?.content ?: return
        requestedPreviews.remove(id)
        brushPreviews = brushPreviews - id
    }

    /** Brush settings reset: the library version of the active preset. */
    fun resetPreset() {
        val id = (brushPreset?.get("id") as? kotlinx.serialization.json.JsonPrimitive)?.content ?: return
        val original = originalPresets[id] ?: return
        editPreset { original }
    }

    fun padStroke(width: Int, height: Int, samples: List<pesto.engine.PadSample>) {
        if (samples.isNotEmpty()) engine.command(Commands.padStroke(width, height, samples))
    }

    fun padClear() = engine.command(Commands.padClear())

    fun applyPressureCurve(points: List<Pair<Float, Float>>) {
        pressureCurve = points
        engine.command(Commands.setPressureCurve(points))
        store.putString(KEY_CURVE, points.joinToString(";") { "${it.first},${it.second}" })
    }

    private fun loadCurve(): List<Pair<Float, Float>> =
        store.getString(KEY_CURVE)?.split(';')?.mapNotNull { p ->
            val (x, y) = p.split(',').takeIf { it.size == 2 } ?: return@mapNotNull null
            (x.toFloatOrNull() ?: return@mapNotNull null) to (y.toFloatOrNull() ?: return@mapNotNull null)
        }?.takeIf { it.size >= 2 } ?: listOf(0f to 0f, 1f to 1f)

    private fun update(change: (BrushSettings) -> BrushSettings) {
        settings[activeBrushId] = change(current)
        sendBrush()
    }

    fun setSize(px: Float) = update { it.copy(size = px.coerceIn(1f, 1000f)) }
    fun setFlow(f: Float) = update { it.copy(flow = f.coerceIn(0f, 1f)) }
    fun setOpacity(o: Float) = update { it.copy(opacity = o.coerceIn(0f, 1f)) }
    fun setSmoothing(s: Float) = update { it.copy(smoothing = s.coerceIn(0f, 100f)) }

    fun setColor(c: Hsva) {
        color = c
        val (r, g, b) = c.rgb()
        engine.command(Commands.setColor(r, g, b, c.a))
    }

    /** Eyedropper progress from the canvas (long press or the Eyedropper tool), canvas-host px. */
    fun pick(phase: pesto.canvas.PickPhase, x: Float, y: Float) {
        when (phase) {
            pesto.canvas.PickPhase.Start -> {
                pickedAny = false
                loupe = Loupe(x, y, color, color)
            }
            pesto.canvas.PickPhase.Move -> loupe = loupe?.copy(x = x, y = y)
            pesto.canvas.PickPhase.End -> {
                if (pickedAny) addRecentColor(color)
                loupe = null
            }
        }
    }

    fun addRecentColor(c: Hsva) {
        recentColors = (listOf(c) + recentColors.filter { it != c }).take(MAX_RECENT_COLORS)
    }

    fun undo() = engine.command(Commands.undo())
    fun redo() = engine.command(Commands.redo())

    private fun layer(id: Long) = layers.firstOrNull { it.id == id }

    fun selectLayer(id: Long) = engine.command(Commands.setActiveLayer(id))
    fun addLayer() = engine.command(Commands.addLayer())
    fun addVectorLayer() = engine.command(Commands.addVectorLayer())
    fun convertToPixel(id: Long) = engine.command(Commands.convertToPixel(id))
    fun deleteLayer(id: Long) = engine.command(Commands.deleteLayer(id))
    fun clearLayer(id: Long) = engine.command(Commands.clearLayer(id))
    fun moveLayer(id: Long, to: Int) = engine.command(Commands.moveLayer(id, to))
    fun duplicateLayer(id: Long) = engine.command(Commands.duplicateLayer(id))
    fun mergeDown(id: Long) = engine.command(Commands.mergeDown(id))
    fun hideOthers(id: Long) = engine.command(Commands.hideOthers(id))
    fun renameLayer(id: Long, name: String) {
        val clean = name.trim()
        if (clean.isNotEmpty()) layer(id)?.let { engine.command(Commands.setLayerProps(id, it.props().copy(name = clean))) }
    }

    fun setEditTarget(mask: Boolean) = engine.command(Commands.setEditTarget(if (mask) "Mask" else "Pixels"))
    fun createMask(id: Long, fromContents: Boolean) = engine.command(Commands.createMask(id, fromContents))
    fun deleteMask(id: Long) = engine.command(Commands.deleteMask(id))
    fun applyMask(id: Long) = engine.command(Commands.applyMask(id))
    fun setMaskEnabled(id: Long, on: Boolean) = layer(id)?.let { engine.command(Commands.setLayerProps(id, it.props().copy(maskEnabled = on))) }
    fun setClipped(id: Long, on: Boolean) = layer(id)?.let { engine.command(Commands.setLayerProps(id, it.props().copy(clipped = on))) }
    fun setCollapsed(id: Long, on: Boolean) = layer(id)?.let { engine.command(Commands.setLayerProps(id, it.props().copy(collapsed = on))) }
    fun setBlend(id: Long, blend: String) = layer(id)?.let { engine.command(Commands.setLayerProps(id, it.props().copy(blend = blend))) }
    fun group(ids: Collection<Long>) = engine.command(Commands.group(ids))
    fun ungroup(id: Long) = engine.command(Commands.ungroup(id))
    fun moveInto(id: Long, group: Long?, index: Int) = engine.command(Commands.moveInto(id, group, index))
    /**
     * Groups `moved` with `target` (a layer dropped onto another). When they are in different
     * groups, `moved` first joins `target`'s group just above it.
     */
    fun groupWith(moved: Long, target: Long) {
        val m = layer(moved) ?: return
        val t = layer(target) ?: return
        if (m.parent != t.parent) {
            val siblings = layers.filter { it.parent == t.parent && it.id != moved }
            moveInto(moved, t.parent, siblings.indexOfFirst { it.id == target } + 1)
        }
        val order = layers.map { it.id }
        group(listOf(moved, target).sortedBy { order.indexOf(it) })
    }

    fun copyLayer(id: Long) { engine.command(Commands.copyLayer(id)); hasLayerClipboard = true }
    fun cutLayer(id: Long) { engine.command(Commands.cutLayer(id)); hasLayerClipboard = true }
    fun pasteLayer() = engine.command(Commands.pasteLayer())

    fun applyPaperColor(c: Hsva) {
        paperColor = c
        val (r, g, b) = c.rgb()
        engine.command(Commands.setBackground(r, g, b, 1f))
    }

    fun startSelectMultiple() {
        selectMultiple = true
        selectedLayers = emptySet()
    }

    fun endSelectMultiple() {
        selectMultiple = false
        selectedLayers = emptySet()
    }

    fun toggleLayerSelection(id: Long) {
        selectedLayers = if (id in selectedLayers) selectedLayers - id else selectedLayers + id
    }

    /** Selection in engine order (bottom to top). */
    private fun selectionInOrder(): List<Long> = layers.map { it.id }.filter { it in selectedLayers }

    fun groupSelection() { if (selectedLayers.isNotEmpty()) group(selectionInOrder()); endSelectMultiple() }
    fun mergeSelection() { if (selectedLayers.size >= 2) engine.command(Commands.mergeMany(selectionInOrder())); endSelectMultiple() }
    fun hideSelection() { if (selectedLayers.isNotEmpty()) engine.command(Commands.setVisibleMany(selectionInOrder(), false)); endSelectMultiple() }
    fun deleteSelection() { if (selectedLayers.isNotEmpty()) engine.command(Commands.deleteMany(selectionInOrder())); endSelectMultiple() }

    /** [id] and everything inside it (a group's contents). */
    fun subtree(id: Long): Set<Long> {
        val out = mutableSetOf(id)
        var added = true
        while (added) {
            added = false
            for (l in layers) if (l.parent in out && out.add(l.id)) added = true
        }
        return out
    }

    /** Whether deleting [id] (a group with its contents) leaves at least one layer behind. */
    fun canDeleteLayer(id: Long): Boolean {
        val doomed = subtree(id)
        return layers.any { it.id !in doomed && !it.isGroup }
    }

    /** Whether deleting the whole multi-selection would leave at least one layer. */
    fun canDeleteSelection(): Boolean {
        val doomed = selectedLayers.flatMap { subtree(it) }.toSet()
        return layers.any { it.id !in doomed && !it.isGroup }
    }

    /** Haptic tick for UI snaps (layer reorder drops). */
    fun hapticTick() = haptics()

    fun toggleVisible(id: Long) = layer(id)?.let { engine.command(Commands.setLayerProps(id, it.props().copy(visible = !it.visible))) }
    fun toggleLock(id: Long) = layer(id)?.let { engine.command(Commands.setLayerProps(id, it.props().copy(locked = !it.locked))) }
    fun toggleAlphaLock(id: Long) = layer(id)?.let { engine.command(Commands.setLayerProps(id, it.props().copy(alphaLock = !it.alphaLock))) }
    fun setLayerOpacity(id: Long, opacity: Float) =
        layer(id)?.let { engine.command(Commands.setLayerProps(id, it.props().copy(opacity = opacity.coerceIn(0f, 1f)))) }

    fun requestThumbnails(max: Int) = layers.forEach { engine.command(Commands.requestThumbnail(it.id, max)) }

    // ---- Selection ---------------------------------------------------------------------------

    /** Touch Shortcut held: add (inner) or subtract (outer ring) instead of the strip's choice. */
    private val effectiveCombine: SelectionCombine
        get() = when (shortcutAction(FrescoTool.Selection, shortcut.mode)) {
            ShortcutAction.AddToSelection -> SelectionCombine.Add
            ShortcutAction.SubtractFromSelection -> SelectionCombine.Subtract
            else -> selectionCombine
        }

    fun selectionAction(name: String) = engine.command(Commands.selectionAction(name))
    fun selectAll() = selectionAction("All")
    fun deselect() = selectionAction("Deselect")
    fun invertSelection() = selectionAction("Invert")
    fun featherSelection(radius: Float) = engine.command(Commands.featherSelection(radius))

    /** Selection bar Transform: the Move & transform tool on the selected part of the layer. */
    fun transformSelection() = selectFrescoTool(FrescoTool.MoveTransform)

    /** Pen/finger drags in the Move & transform or Selection tool (screen px of the canvas view). */
    fun toolPointer(phase: pesto.canvas.PickPhase, x: Float, y: Float) {
        if (transformMode) return transformPointer(phase, x, y)
        if (!selectionMode) return
        val p = if (x.isNaN() || y.isNaN()) lastToolPoint else view.screenToCanvas(x, y)
        if (p == null) return
        lastToolPoint = p
        when (phase) {
            pesto.canvas.PickPhase.Start -> {
                if (selectionKind == SelectionKind.MagicWand) {
                    engine.command(Commands.selectWand(p.first, p.second, wandTolerance / 100f, wandAllLayers, effectiveCombine.engine))
                    return
                }
                val draft = selectionDraft?.takeIf { it.kind == SelectionKind.Polygon && selectionKind == SelectionKind.Polygon }
                    ?: SelectionDraft(selectionKind)
                draft.start(p.first, p.second)
                selectionDraft = draft
            }
            pesto.canvas.PickPhase.Move -> selectionDraft?.move(p.first, p.second)
            pesto.canvas.PickPhase.End -> {
                val draft = selectionDraft ?: return
                val shape = draft.end(p.first, p.second, POLYGON_CLOSE_SCREEN_PX / view.zoom)
                if (shape != null) {
                    engine.command(Commands.selectPolygon(shape, effectiveCombine.engine))
                    selectionDraft = null
                } else if (draft.kind != SelectionKind.Polygon) {
                    // Too small to select anything: a tap deselects (Fresco), unless adding/subtracting.
                    if (effectiveCombine == SelectionCombine.Replace && hasSelection) deselect()
                    selectionDraft = null
                }
            }
        }
        selectionDraftVersion++
    }

    /** Drops an unfinished polygon (switching shape or tool). */
    fun cancelSelectionDraft() {
        selectionDraft = null
        selectionDraftVersion++
    }

    // ---- Move & transform --------------------------------------------------------------------

    fun beginTransform() {
        if (transformPending) return
        transformPending = true
        engine.command(Commands.transformBegin())
    }

    /** Applies the box (Done). The tool stays selected and boxes the layer again. */
    fun commitTransform() {
        if (transform == null) return
        engine.command(Commands.transformCommit())
    }

    /** Puts the layer back (Cancel). */
    fun cancelTransform() {
        if (transform == null) return
        engine.command(Commands.transformCancel())
    }

    fun flipTransform(horizontal: Boolean) = editTransform { it.flip(horizontal) }
    fun resetTransform() = editTransform { it.reset() }

    private fun editTransform(change: (TransformSession) -> Unit) {
        val t = transform ?: return
        change(t)
        sendTransform(t)
    }

    private fun sendTransform(t: TransformSession) {
        transformVersion++
        engine.command(Commands.transformUpdate(t.matrix.toList()))
    }

    /** A drag on the canvas in the Move & transform tool (screen px of the canvas view). */
    fun transformPointer(phase: pesto.canvas.PickPhase, x: Float, y: Float) {
        val t = transform ?: return
        if (phase == pesto.canvas.PickPhase.End) return t.up()
        val (cx, cy) = view.screenToCanvas(x, y)
        when (phase) {
            pesto.canvas.PickPhase.Start -> t.down(cx, cy, TRANSFORM_HANDLE_SCREEN_PX / view.zoom)
            else -> if (t.move(cx, cy)) sendTransform(t)
        }
    }

    // ---- Motion -----------------------------------------------------------------------------

    /** Opens/closes Fresco's Motion bar (creates Frame 1 from the layers the first time). */
    fun toggleMotion() {
        if (motionEnabled) engine.command(Commands.motionDisable()) else engine.command(Commands.motionEnable())
    }

    fun addFrame() = engine.command(Commands.addFrame())
    fun duplicateFrame() = engine.command(Commands.duplicateFrame())
    fun deleteFrame(index: Int) = engine.command(Commands.deleteFrame(index))
    fun selectFrame(index: Int) = engine.command(Commands.selectFrame(index))
    fun moveFrame(from: Int, to: Int) = engine.command(Commands.moveFrame(from, to))
    fun playPauseMotion() {
        if (motion?.playing == true) engine.command(Commands.pauseMotion()) else engine.command(Commands.playMotion())
    }

    fun setMotionSettings(
        fps: Int? = null,
        playback: String? = null,
        onionSkin: Boolean? = null,
        onionFrames: Int? = null,
        onionOpacity: Float? = null,
    ) = engine.command(Commands.motionSettings(fps, playback, onionSkin, onionFrames, onionOpacity))

    /** Frame thumbnails for the timeline strip (they change when the frame list changes). */
    fun requestFrameThumbnails(max: Int = FRAME_THUMB_PX) {
        val m = motion ?: return
        m.frames.forEachIndexed { i, _ -> engine.command(Commands.requestFrameThumbnail(i, max)) }
    }

    /**
     * Bumped when the current frame's artwork may have changed (pen-up, undo/redo). The Motion bar
     * refreshes that thumbnail once drawing has paused: rendering one composites the whole canvas,
     * so it stays off the pen-up path, and the last change is never dropped.
     */
    var frameThumbVersion by mutableStateOf(0)
        private set

    /** Refreshes the current frame's thumbnail. */
    fun requestCurrentFrameThumbnail() {
        val m = motion ?: return
        if (m.frames.isEmpty() || m.playing) return
        engine.command(Commands.requestFrameThumbnail(m.current, FRAME_THUMB_PX))
    }
}

const val MAX_RECENT_COLORS = 18

/** A polygon closes when a tap lands this close (screen px) to its first corner. */
const val POLYGON_CLOSE_SCREEN_PX = 24f

/** Transform handles grab within this many screen px. */
const val TRANSFORM_HANDLE_SCREEN_PX = 28f

/** Frame thumbnail size requested for the Motion strip, px. */
const val FRAME_THUMB_PX = 124

/** Quiet time after the last change before the current frame's thumbnail is re-rendered, ms. */
const val FRAME_THUMB_DELAY_MS = 750L
const val MAX_RECENT_BRUSHES = 10
/** Brush card preview size in px. */
const val PREVIEW_W = 440
const val PREVIEW_H = 96
private const val KEY_FAVORITES = "brushes.favorites"
private const val KEY_RECENTS = "brushes.recent"
private const val KEY_HIDDEN = "brushes.hiddenCategories"
private const val KEY_CURVE = "input.pressureCurve"

private val start = kotlin.time.TimeSource.Monotonic.markNow()

/** Monotonic milliseconds since app start. */
fun clockMs(): Long = start.elapsedNow().inWholeMilliseconds
