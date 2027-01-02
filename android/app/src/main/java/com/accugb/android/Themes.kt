package com.accugb.android

import android.graphics.Color

data class AccuThemePalette(
    val label: String,
    val bg: Int,
    val chrome: Int,
    val text: Int,
    val muted: Int
)

object AccuThemes {
    private data class Def(val label: String, val dark: Boolean, val r: Int, val g: Int, val b: Int, val intensity: Float = 1f)

    private val defs = listOf(
        Def("Dark", true, 31, 31, 31),
        Def("Light", false, 244, 244, 244),
        Def("GB Off-White", false, 214, 210, 196),
        Def("GB White", false, 255, 255, 255, 1.6f),
        Def("GB Red", true, 168, 50, 50),
        Def("GB Black", true, 10, 10, 10, 1.6f),
        Def("GB Green", true, 39, 128, 74),
        Def("GB Yellow", false, 242, 194, 48),
        Def("GB Blue", true, 43, 76, 155),
        Def("GB Hot Pink", true, 214, 51, 108),
        Def("GB Pink", false, 242, 167, 195),
        Def("MGB Silver", false, 192, 196, 204),
        Def("MGB Purple", true, 108, 74, 176),
        Def("MGB Ice Blue", false, 168, 204, 232),
        Def("MGB Emerald", true, 14, 122, 95),
        Def("MGB Gold", false, 207, 165, 58),
        Def("MGB Light Green", false, 168, 216, 168),
        Def("GBC Atomic Purple", true, 124, 107, 217),
        Def("GBC Berry", true, 184, 31, 77),
        Def("GBC Dandelion", false, 255, 201, 7),
        Def("GBC Grape", true, 134, 46, 156),
        Def("GBC Teal", true, 23, 133, 130),
        Def("GBC Kiwi", false, 168, 194, 86),
        Def("GBC Orange", true, 217, 123, 34)
    )

    val labels: Array<String> = defs.map { it.label }.toTypedArray()

    fun size(): Int = defs.size

    private fun mix(c1: Int, c2: Int, t: Float): Int {
        val r = (Color.red(c1) + (Color.red(c2) - Color.red(c1)) * t).toInt().coerceIn(0, 255)
        val g = (Color.green(c1) + (Color.green(c2) - Color.green(c1)) * t).toInt().coerceIn(0, 255)
        val b = (Color.blue(c1) + (Color.blue(c2) - Color.blue(c1)) * t).toInt().coerceIn(0, 255)
        return Color.rgb(r, g, b)
    }

    fun get(index: Int): AccuThemePalette {
        val d = defs[index.coerceIn(0, defs.lastIndex)]
        if (index == 0) {
            return AccuThemePalette(
                d.label,
                Color.rgb(20, 20, 20),
                Color.rgb(31, 31, 31),
                Color.rgb(245, 245, 245),
                Color.rgb(154, 154, 154)
            )
        }
        if (index == 1) {
            return AccuThemePalette(
                d.label,
                Color.rgb(232, 232, 232),
                Color.rgb(244, 244, 244),
                Color.rgb(20, 20, 20),
                Color.rgb(94, 94, 94)
            )
        }
        val shell = Color.rgb(d.r, d.g, d.b)
        val extreme = if (d.dark) Color.BLACK else Color.WHITE
        val ink = if (d.dark) Color.rgb(245, 245, 245) else Color.rgb(20, 20, 20)
        val bg = mix(shell, extreme, if (d.dark) 0.35f else 0.12f)
        val muted = mix(ink, shell, 0.35f)
        return AccuThemePalette(d.label, bg, shell, ink, muted)
    }
}
