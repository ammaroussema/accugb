import SwiftUI
import UIKit

struct TouchControlsView: UIViewRepresentable {
    let onButtonChanged: (Int, Bool) -> Void

    func makeUIView(context: Context) -> TouchOverlayUIView {
        let view = TouchOverlayUIView()
        view.backgroundColor = .clear
        view.isMultipleTouchEnabled = true
        view.onButtonChanged = onButtonChanged
        return view
    }

    func updateUIView(_ uiView: TouchOverlayUIView, context: Context) {
        uiView.onButtonChanged = onButtonChanged
    }

    final class TouchOverlayUIView: UIView {
        var onButtonChanged: ((Int, Bool) -> Void)?
        private var currentMask = [Bool](repeating: false, count: 8)
        private var activeTouches = Set<UITouch>()

        private var dpadCenter: CGPoint = .zero
        private var dpadRadius: CGFloat = 60
        private var aCenter: CGPoint = .zero
        private var bCenter: CGPoint = .zero
        private var abRadius: CGFloat = 30
        private var selectRect: CGRect = .zero
        private var startRect: CGRect = .zero

        override func layoutSubviews() {
            super.layoutSubviews()
            let w = bounds.width
            let h = bounds.height
            let unit = min(w, h)
            let safeB = safeAreaInsets.bottom
            let safeL = safeAreaInsets.left
            let safeR = safeAreaInsets.right

            dpadRadius = min(max(unit * 0.16, 48), 86)
            dpadCenter = CGPoint(x: safeL + dpadRadius + 24, y: h - safeB - dpadRadius - 24)

            abRadius = min(max(unit * 0.075, 26), 44)
            aCenter = CGPoint(x: w - safeR - abRadius - 24, y: h - safeB - abRadius - 52)
            bCenter = CGPoint(x: aCenter.x - abRadius * 2.15, y: aCenter.y + abRadius * 0.72)

            let pillW = min(max(unit * 0.14, 48), 80)
            let pillH = min(max(pillW * 0.42, 22), 34)
            let pillY = h - safeB - pillH - 14
            selectRect = CGRect(x: w * 0.5 - pillW - 8, y: pillY, width: pillW, height: pillH)
            startRect = CGRect(x: w * 0.5 + 8, y: pillY, width: pillW, height: pillH)
            setNeedsDisplay()
        }

        override func draw(_ rect: CGRect) {
            guard let ctx = UIGraphicsGetCurrentContext() else { return }
            let arm = dpadRadius * 0.38
            drawBox(ctx, CGRect(x: dpadCenter.x - arm, y: dpadCenter.y - dpadRadius, width: arm * 2, height: dpadRadius - arm * 0.4), active: currentMask[2])
            drawBox(ctx, CGRect(x: dpadCenter.x - arm, y: dpadCenter.y + arm * 0.4, width: arm * 2, height: dpadRadius - arm * 0.4), active: currentMask[3])
            drawBox(ctx, CGRect(x: dpadCenter.x - dpadRadius, y: dpadCenter.y - arm, width: dpadRadius - arm * 0.4, height: arm * 2), active: currentMask[1])
            drawBox(ctx, CGRect(x: dpadCenter.x + arm * 0.4, y: dpadCenter.y - arm, width: dpadRadius - arm * 0.4, height: arm * 2), active: currentMask[0])

            drawCircle(ctx, center: bCenter, radius: abRadius, label: "B", active: currentMask[5])
            drawCircle(ctx, center: aCenter, radius: abRadius, label: "A", active: currentMask[4])
            drawPill(ctx, rect: selectRect, label: "SEL", active: currentMask[6])
            drawPill(ctx, rect: startRect, label: "STA", active: currentMask[7])
        }

        private func drawBox(_ ctx: CGContext, _ r: CGRect, active: Bool) {
            ctx.setFillColor(UIColor(white: active ? 0.42 : 0.14, alpha: active ? 0.78 : 0.5).cgColor)
            ctx.setStrokeColor(UIColor(white: 0.85, alpha: 0.6).cgColor)
            ctx.setLineWidth(1.5)
            ctx.fill(r)
            ctx.stroke(r)
        }

        private func drawCircle(_ ctx: CGContext, center: CGPoint, radius: CGFloat, label: String, active: Bool) {
            let r = CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2)
            ctx.setFillColor(UIColor(white: active ? 0.42 : 0.14, alpha: active ? 0.78 : 0.5).cgColor)
            ctx.setStrokeColor(UIColor(white: 0.85, alpha: 0.6).cgColor)
            ctx.setLineWidth(1.5)
            ctx.fillEllipse(in: r)
            ctx.strokeEllipse(in: r)
            drawText(label, in: r, size: radius * 0.55)
        }

        private func drawPill(_ ctx: CGContext, rect: CGRect, label: String, active: Bool) {
            drawBox(ctx, rect, active: active)
            drawText(label, in: rect, size: rect.height * 0.45)
        }

        private func drawText(_ text: String, in rect: CGRect, size: CGFloat) {
            let attrs: [NSAttributedString.Key: Any] = [
                .font: UIFont.monospacedSystemFont(ofSize: size, weight: .bold),
                .foregroundColor: UIColor(white: 0.94, alpha: 0.9),
            ]
            let sz = (text as NSString).size(withAttributes: attrs)
            let p = CGPoint(x: rect.midX - sz.width * 0.5, y: rect.midY - sz.height * 0.5)
            (text as NSString).draw(at: p, withAttributes: attrs)
        }

        override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
            activeTouches.formUnion(touches)
            recompute()
        }

        override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
            recompute()
        }

        override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
            activeTouches.subtract(touches)
            recompute()
        }

        override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
            activeTouches.subtract(touches)
            recompute()
        }

        private func recompute() {
            var next = [Bool](repeating: false, count: 8)
            for touch in activeTouches {
                let p = touch.location(in: self)
                let dx = p.x - dpadCenter.x
                let dy = p.y - dpadCenter.y
                if hypot(dx, dy) <= dpadRadius * 1.35 {
                    let dead = dpadRadius * 0.22
                    if dx > dead { next[0] = true }
                    if dx < -dead { next[1] = true }
                    if dy < -dead { next[2] = true }
                    if dy > dead { next[3] = true }
                    continue
                }
                if hypot(p.x - aCenter.x, p.y - aCenter.y) <= abRadius * 1.35 {
                    next[4] = true
                    continue
                }
                if hypot(p.x - bCenter.x, p.y - bCenter.y) <= abRadius * 1.35 {
                    next[5] = true
                    continue
                }
                if selectRect.contains(p) {
                    next[6] = true
                    continue
                }
                if startRect.contains(p) {
                    next[7] = true
                }
            }
            var changed = false
            for i in 0..<8 {
                if next[i] != currentMask[i] {
                    currentMask[i] = next[i]
                    onButtonChanged?(i, next[i])
                    changed = true
                }
            }
            if changed {
                setNeedsDisplay()
            }
        }
    }
}
