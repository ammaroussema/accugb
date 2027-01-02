package com.accugb.android

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.view.MotionEvent
import android.view.View
import kotlin.math.hypot
import kotlin.math.min

class TouchControlsView(
    context: Context,
    private val onButtonChanged: (button: Int, pressed: Boolean) -> Unit
) : View(context) {
    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(120, 36, 36, 36)
        style = Paint.Style.FILL
    }
    private val activePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(190, 100, 100, 100)
        style = Paint.Style.FILL
    }
    private val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(150, 220, 220, 220)
        style = Paint.Style.STROKE
        strokeWidth = 3f
    }
    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(230, 240, 240, 240)
        textAlign = Paint.Align.CENTER
    }

    private var dpadCx = 0f
    private var dpadCy = 0f
    private var dpadRadius = 0f
    private var aCx = 0f
    private var aCy = 0f
    private var bCx = 0f
    private var bCy = 0f
    private var abRadius = 0f
    private val selectRect = RectF()
    private val startRect = RectF()

    private val currentMask = BooleanArray(8)
    private val nextMask = BooleanArray(8)

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        val unit = min(w, h).toFloat()
        dpadRadius = (unit * 0.16f).coerceIn(90f, 190f)
        dpadCx = dpadRadius + 48f
        dpadCy = h - dpadRadius - 48f

        abRadius = (unit * 0.075f).coerceIn(48f, 96f)
        aCx = w - abRadius - 48f
        aCy = h - abRadius - 108f
        bCx = aCx - abRadius * 2.15f
        bCy = aCy + abRadius * 0.72f

        val pillW = (unit * 0.14f).coerceIn(88f, 160f)
        val pillH = (pillW * 0.42f).coerceIn(38f, 64f)
        val pillY = h - pillH - 28f
        val midX = w * 0.5f
        selectRect.set(midX - pillW - 14f, pillY, midX - 14f, pillY + pillH)
        startRect.set(midX + 14f, pillY, midX + pillW + 14f, pillY + pillH)
        textPaint.textSize = (abRadius * 0.58f).coerceAtLeast(24f)
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val arm = dpadRadius * 0.38f
        drawRectButton(canvas, dpadCx - arm, dpadCy - dpadRadius, dpadCx + arm, dpadCy - arm * 0.4f, currentMask[2])
        drawRectButton(canvas, dpadCx - arm, dpadCy + arm * 0.4f, dpadCx + arm, dpadCy + dpadRadius, currentMask[3])
        drawRectButton(canvas, dpadCx - dpadRadius, dpadCy - arm, dpadCx - arm * 0.4f, dpadCy + arm, currentMask[1])
        drawRectButton(canvas, dpadCx + arm * 0.4f, dpadCy - arm, dpadCx + dpadRadius, dpadCy + arm, currentMask[0])

        drawRoundButton(canvas, bCx, bCy, abRadius, "B", currentMask[5])
        drawRoundButton(canvas, aCx, aCy, abRadius, "A", currentMask[4])

        drawPillButton(canvas, selectRect, "SEL", currentMask[6])
        drawPillButton(canvas, startRect, "STA", currentMask[7])
    }

    private fun drawRectButton(canvas: Canvas, l: Float, t: Float, r: Float, b: Float, pressed: Boolean) {
        val paint = if (pressed) activePaint else fillPaint
        canvas.drawRect(l, t, r, b, paint)
        canvas.drawRect(l, t, r, b, strokePaint)
    }

    private fun drawRoundButton(canvas: Canvas, cx: Float, cy: Float, r: Float, label: String, pressed: Boolean) {
        canvas.drawCircle(cx, cy, r, if (pressed) activePaint else fillPaint)
        canvas.drawCircle(cx, cy, r, strokePaint)
        val baseline = cy - (textPaint.descent() + textPaint.ascent()) * 0.5f
        canvas.drawText(label, cx, baseline, textPaint)
    }

    private fun drawPillButton(canvas: Canvas, rect: RectF, label: String, pressed: Boolean) {
        canvas.drawRect(rect, if (pressed) activePaint else fillPaint)
        canvas.drawRect(rect, strokePaint)
        val baseline = rect.centerY() - (textPaint.descent() + textPaint.ascent()) * 0.5f
        val oldSize = textPaint.textSize
        textPaint.textSize = oldSize * 0.72f
        canvas.drawText(label, rect.centerX(), baseline, textPaint)
        textPaint.textSize = oldSize
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        nextMask.fill(false)
        val action = event.actionMasked
        val skipIdx = if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP || action == MotionEvent.ACTION_CANCEL) {
            if (action == MotionEvent.ACTION_POINTER_UP) event.actionIndex else -1
        } else {
            -2
        }

        if (action != MotionEvent.ACTION_CANCEL && action != MotionEvent.ACTION_UP) {
            for (i in 0 until event.pointerCount) {
                if (i == skipIdx) continue
                val x = event.getX(i)
                val y = event.getY(i)
                hitTest(x, y)
            }
        }

        var changed = false
        for (b in 0..7) {
            if (nextMask[b] != currentMask[b]) {
                currentMask[b] = nextMask[b]
                onButtonChanged(b, nextMask[b])
                changed = true
            }
        }
        if (changed) {
            invalidate()
        }
        return true
    }

    private fun hitTest(x: Float, y: Float) {
        val dx = x - dpadCx
        val dy = y - dpadCy
        val dist = hypot(dx, dy)
        if (dist <= dpadRadius * 1.35f) {
            val dead = dpadRadius * 0.22f
            if (dx > dead) nextMask[0] = true
            if (dx < -dead) nextMask[1] = true
            if (dy < -dead) nextMask[2] = true
            if (dy > dead) nextMask[3] = true
            return
        }
        if (hypot(x - aCx, y - aCy) <= abRadius * 1.35f) {
            nextMask[4] = true
            return
        }
        if (hypot(x - bCx, y - bCy) <= abRadius * 1.35f) {
            nextMask[5] = true
            return
        }
        if (selectRect.contains(x, y)) {
            nextMask[6] = true
            return
        }
        if (startRect.contains(x, y)) {
            nextMask[7] = true
        }
    }
}
