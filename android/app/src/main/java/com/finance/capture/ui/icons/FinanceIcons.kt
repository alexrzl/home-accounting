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
    val Note: ImageVector by lazy { lineIcon("Note", NOTE) }
    val Check: ImageVector by lazy { lineIcon("Check", CHECK) }
    val Edit: ImageVector by lazy { lineIcon("Edit", EDIT) }
    val Lock: ImageVector by lazy { lineIcon("Lock", LOCK) }
    val Info: ImageVector by lazy { lineIcon("Info", INFO) }
    val Calculator: ImageVector by lazy { lineIcon("Calculator", CALCULATOR) }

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

    private const val NOTE =
        "M8.6 4.5h6.8a3 3 0 0 1 3 3v9a3 3 0 0 1-3 3H8.6a3 3 0 0 1-3-3v-9a3 3 0 0 1 3-3Z " +
            "M8.3 9l1.1 1.1 2-2 M13.8 9.2h2.1 M8.3 13.5l1.1 1.1 2-2 M13.8 13.7h2.1"

    private const val CHECK = "M5.2 12.4l4.1 4.1 9.4-9.4"

    private const val EDIT =
        "M4.5 19.4l4.1-.9L19.2 7.9a2 2 0 0 0 0-2.8l-.3-.3a2 2 0 0 0-2.8 0L5.5 15.4l-1 4Z " +
            "M14 6.8l3.2 3.2"

    private const val LOCK =
        "M7.5 10.2h9a2 2 0 0 1 2 2v6.2a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-6.2a2 2 0 0 1 2-2Z " +
            "M8.6 10.2V7.7a3.4 3.4 0 0 1 6.8 0v2.5"

    private const val INFO =
        "M12 20.6a8.6 8.6 0 1 0 0-17.2 8.6 8.6 0 0 0 0 17.2Z M12 10.6v5.2 M12 7.5v.01"

    private const val CALCULATOR =
        "M7.2 3.7h9.6a2.4 2.4 0 0 1 2.4 2.4v11.8a2.4 2.4 0 0 1-2.4 2.4H7.2" +
            "a2.4 2.4 0 0 1-2.4-2.4V6.1a2.4 2.4 0 0 1 2.4-2.4Z " +
            "M8.1 7.4h7.8v3.1H8.1Z " +
            "M8.7 14.1h.01 M12 14.1h.01 M15.3 14.1h.01 " +
            "M8.7 17h.01 M12 17h.01 M15.3 17h.01"
}
