package com.finance.capture.ui.icons

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.dp

/**
 * Иконки интерфейса из бренд-набора (branding/ui-icons, стиль line 1.5).
 * SVG-пути парсятся [PathParser] в ImageVector, поэтому геометрия совпадает
 * с веб-версией и её не нужно перерисовывать вручную.
 */
object FinanceIcons {

    val Camera: ImageVector by lazy { lineIcon("Camera", CAMERA) }
    val Receipt: ImageVector by lazy { lineIcon("Receipt", RECEIPT) }
    val Cloud: ImageVector by lazy { lineIcon("Cloud", CLOUD) }
    val Menu: ImageVector by lazy { lineIcon("Menu", MENU) }
    val Search: ImageVector by lazy { lineIcon("Search", SEARCH) }
    val Filter: ImageVector by lazy { lineIcon("Filter", FILTER) }
    val Sync: ImageVector by lazy { lineIcon("Sync", SYNC) }
    val ChevronRight: ImageVector by lazy { lineIcon("ChevronRight", CHEVRON) }
    val Back: ImageVector by lazy { lineIcon("Back", BACK) }
    val Plus: ImageVector by lazy { lineIcon("Plus", PLUS) }
    val Close: ImageVector by lazy { lineIcon("Close", CLOSE) }

    private fun lineIcon(name: String, pathData: String): ImageVector =
        ImageVector.Builder(
            name = name,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).addPath(
            pathData = PathParser().parsePathString(pathData).toNodes(),
            fill = null,
            stroke = SolidColor(Color.Black),
            strokeLineWidth = 1.5f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ).build()

    private const val CAMERA =
        "M4.6 8.2h1.9l1.5-2.1h7.9l1.6 2.1h1.9a1.6 1.6 0 0 1 1.6 1.6v8.3" +
            "a1.6 1.6 0 0 1-1.6 1.6H4.6A1.6 1.6 0 0 1 3 18.1V9.8a1.6 1.6 0 0 1 1.6-1.6Z " +
            "M12 17.1a3.3 3.3 0 1 0 0-6.6 3.3 3.3 0 0 0 0 6.6Z"

    private const val RECEIPT =
        "M6 5.4A2.4 2.4 0 0 1 8.4 3h7.2A2.4 2.4 0 0 1 18 5.4v14.1l-2 1.5-2-1.5-2 1.5-2-1.5-2 1.5Z " +
            "M9.1 7.9h5.8 M9.1 11.5h3.8"

    private const val CLOUD =
        "M17.3 19H7.6a6.6 6.6 0 1 1 1.1-13.1 5.9 5.9 0 0 1 10.9 3.2 4.4 4.4 0 0 1-2.3 9.9Z"

    private const val MENU =
        "M4 6.6h16 M4 12h16 M4 17.4h16"

    private const val SEARCH =
        "M10.9 17.2a6.3 6.3 0 1 0 0-12.6 6.3 6.3 0 0 0 0 12.6Z M15.6 15.6l4.6 4.6"

    private const val FILTER =
        "M3.6 7.2h9.4 M16.9 7.2h3.5 " +
            "M14.9 9.1a1.9 1.9 0 1 0 0-3.8 1.9 1.9 0 0 0 0 3.8Z " +
            "M3.6 16.8h3.5 M10.9 16.8h9.5 " +
            "M8.9 18.7a1.9 1.9 0 1 0 0-3.8 1.9 1.9 0 0 0 0 3.8Z"

    private const val SYNC =
        "M20.6 12a8.6 8.6 0 1 1-2.5-6.1 M20.8 3.6v5.1h-5.1"

    private const val CHEVRON = "M9.5 5.8 15.7 12l-6.2 6.2"

    private const val BACK = "M14.5 5.8 8.3 12l6.2 6.2"

    private const val PLUS = "M12 5.2v13.6 M5.2 12h13.6"

    private const val CLOSE = "M6.2 6.2l11.6 11.6 M17.8 6.2 6.2 17.8"
}
