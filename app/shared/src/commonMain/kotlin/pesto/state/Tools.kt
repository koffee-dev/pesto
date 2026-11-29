package pesto.state

/**
 * Fresco's left-column tools in column order. [built] is false for tools whose engine feature
 * arrives in a later project; their buttons stay visible and show a toast instead.
 */
enum class FrescoTool(val label: String, val hasSubmenu: Boolean, val built: Boolean) {
    PixelBrush("Pixel brushes", hasSubmenu = true, built = true),
    LiveBrush("Live brushes", hasSubmenu = true, built = false),
    VectorBrush("Vector brushes", hasSubmenu = true, built = false),
    Eraser("Eraser", hasSubmenu = true, built = true),
    Smudge("Smudge", hasSubmenu = true, built = false),
    MoveTransform("Move and transform", hasSubmenu = true, built = false),
    Selection("Selection tools", hasSubmenu = true, built = false),
    Fill("Fill", hasSubmenu = false, built = false),
    Shapes("Shapes", hasSubmenu = true, built = false),
    Type("Type", hasSubmenu = false, built = false),
    Eyedropper("Eyedropper", hasSubmenu = false, built = true),
    PlaceImage("Place image", hasSubmenu = false, built = false),
    Color("Color", hasSubmenu = false, built = true),
}
