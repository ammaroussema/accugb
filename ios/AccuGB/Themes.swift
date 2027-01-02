import SwiftUI

struct AccuThemePalette {
    let label: String
    let bg: Color
    let chrome: Color
    let text: Color
    let muted: Color
}

enum AccuThemes {
    private struct Def {
        let label: String
        let dark: Bool
        let r: Double
        let g: Double
        let b: Double
    }

    private static let defs: [Def] = [
        Def(label: "Dark", dark: true, r: 31, g: 31, b: 31),
        Def(label: "Light", dark: false, r: 244, g: 244, b: 244),
        Def(label: "GB Off-White", dark: false, r: 214, g: 210, b: 196),
        Def(label: "GB White", dark: false, r: 255, g: 255, b: 255),
        Def(label: "GB Red", dark: true, r: 168, g: 50, b: 50),
        Def(label: "GB Black", dark: true, r: 10, g: 10, b: 10),
        Def(label: "GB Green", dark: true, r: 39, g: 128, b: 74),
        Def(label: "GB Yellow", dark: false, r: 242, g: 194, b: 48),
        Def(label: "GB Blue", dark: true, r: 43, g: 76, b: 155),
        Def(label: "GB Hot Pink", dark: true, r: 214, g: 51, b: 108),
        Def(label: "GB Pink", dark: false, r: 242, g: 167, b: 195),
        Def(label: "MGB Silver", dark: false, r: 192, g: 196, b: 204),
        Def(label: "MGB Purple", dark: true, r: 108, g: 74, b: 176),
        Def(label: "MGB Ice Blue", dark: false, r: 168, g: 204, b: 232),
        Def(label: "MGB Emerald", dark: true, r: 14, g: 122, b: 95),
        Def(label: "MGB Gold", dark: false, r: 207, g: 165, b: 58),
        Def(label: "MGB Light Green", dark: false, r: 168, g: 216, b: 168),
        Def(label: "GBC Atomic Purple", dark: true, r: 124, g: 107, b: 217),
        Def(label: "GBC Berry", dark: true, r: 184, g: 31, b: 77),
        Def(label: "GBC Dandelion", dark: false, r: 255, g: 201, b: 7),
        Def(label: "GBC Grape", dark: true, r: 134, g: 46, b: 156),
        Def(label: "GBC Teal", dark: true, r: 23, g: 133, b: 130),
        Def(label: "GBC Kiwi", dark: false, r: 168, g: 194, b: 86),
        Def(label: "GBC Orange", dark: true, r: 217, g: 123, b: 34),
    ]

    static var labels: [String] { defs.map { $0.label } }

    static func get(_ index: Int) -> AccuThemePalette {
        let idx = max(0, min(index, defs.count - 1))
        let d = defs[idx]
        if idx == 0 {
            return AccuThemePalette(
                label: d.label,
                bg: Color(red: 20 / 255, green: 20 / 255, blue: 20 / 255),
                chrome: Color(red: 31 / 255, green: 31 / 255, blue: 31 / 255),
                text: Color(white: 0.96),
                muted: Color(white: 0.62)
            )
        }
        if idx == 1 {
            return AccuThemePalette(
                label: d.label,
                bg: Color(red: 232 / 255, green: 232 / 255, blue: 232 / 255),
                chrome: Color(red: 244 / 255, green: 244 / 255, blue: 244 / 255),
                text: Color(white: 0.08),
                muted: Color(white: 0.37)
            )
        }
        let ex: (Double, Double, Double) = d.dark ? (0, 0, 0) : (255, 255, 255)
        let ink: (Double, Double, Double) = d.dark ? (245, 245, 245) : (20, 20, 20)
        let bt = d.dark ? 0.35 : 0.12
        let bg = Color(
            red: (d.r + (ex.0 - d.r) * bt) / 255,
            green: (d.g + (ex.1 - d.g) * bt) / 255,
            blue: (d.b + (ex.2 - d.b) * bt) / 255
        )
        let chrome = Color(red: d.r / 255, green: d.g / 255, blue: d.b / 255)
        let text = Color(red: ink.0 / 255, green: ink.1 / 255, blue: ink.2 / 255)
        let muted = Color(
            red: (ink.0 + (d.r - ink.0) * 0.35) / 255,
            green: (ink.1 + (d.g - ink.1) * 0.35) / 255,
            blue: (ink.2 + (d.b - ink.2) * 0.35) / 255
        )
        return AccuThemePalette(label: d.label, bg: bg, chrome: chrome, text: text, muted: muted)
    }
}
