package com.accugb.android

import android.content.Context
import android.opengl.GLES30
import android.opengl.GLSurfaceView
import java.nio.ByteBuffer
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

class GameSurfaceView(context: Context) : GLSurfaceView(context) {
    private val rendererImpl = FrameRenderer()

    init {
        setEGLContextClientVersion(3)
        setRenderer(rendererImpl)
        renderMode = RENDERMODE_WHEN_DIRTY
    }

    fun submitFrame(pixels: ByteBuffer, width: Int, height: Int) {
        rendererImpl.updateFrame(pixels, width, height)
        requestRender()
    }

    fun setShaderPreset(preset: Int) {
        rendererImpl.shaderPreset = preset
        requestRender()
    }

    fun setIntegerScale(enabled: Boolean) {
        rendererImpl.integerScale = enabled
        requestRender()
    }

    private class FrameRenderer : Renderer {
        private val lock = Any()
        private var pendingBuffer: ByteBuffer = ByteBuffer.allocateDirect(256 * 224 * 4)
        private var srcW = 160
        private var srcH = 144
        private var texW = 0
        private var texH = 0
        private var viewW = 1
        private var viewH = 1
        private var hasFrame = false
        private var program = 0
        private var texId = 0
        private var sampNearest = 0
        private var sampLinear = 0
        private var uTexNearest = 0
        private var uTexLinear = 0
        private var uSrcSize = 0
        private var uDstSize = 0
        private var uPreset = 0
        private val vao = IntArray(1)

        @Volatile
        var shaderPreset = 0

        @Volatile
        var integerScale = true

        fun updateFrame(src: ByteBuffer, width: Int, height: Int) {
            synchronized(lock) {
                val needed = width * height * 4
                if (pendingBuffer.capacity() < needed) {
                    pendingBuffer = ByteBuffer.allocateDirect(needed)
                }
                pendingBuffer.clear()
                src.position(0)
                src.limit(needed)
                pendingBuffer.put(src)
                pendingBuffer.flip()
                srcW = width
                srcH = height
                hasFrame = true
            }
        }

        override fun onSurfaceCreated(gl: GL10?, config: EGLConfig?) {
            GLES30.glClearColor(0.08f, 0.08f, 0.08f, 1.0f)
            val vs = compileShader(GLES30.GL_VERTEX_SHADER, VERT_SRC)
            val fs = compileShader(GLES30.GL_FRAGMENT_SHADER, FRAG_SRC)
            program = GLES30.glCreateProgram()
            GLES30.glAttachShader(program, vs)
            GLES30.glAttachShader(program, fs)
            GLES30.glLinkProgram(program)
            GLES30.glDeleteShader(vs)
            GLES30.glDeleteShader(fs)

            GLES30.glGenVertexArrays(1, vao, 0)
            val texIds = IntArray(1)
            GLES30.glGenTextures(1, texIds, 0)
            texId = texIds[0]

            val samplers = IntArray(2)
            GLES30.glGenSamplers(2, samplers, 0)
            sampNearest = samplers[0]
            sampLinear = samplers[1]

            GLES30.glSamplerParameteri(sampNearest, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_NEAREST)
            GLES30.glSamplerParameteri(sampNearest, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_NEAREST)
            GLES30.glSamplerParameteri(sampNearest, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
            GLES30.glSamplerParameteri(sampNearest, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)

            GLES30.glSamplerParameteri(sampLinear, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
            GLES30.glSamplerParameteri(sampLinear, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
            GLES30.glSamplerParameteri(sampLinear, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
            GLES30.glSamplerParameteri(sampLinear, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)

            uTexNearest = GLES30.glGetUniformLocation(program, "u_tex_nearest")
            uTexLinear = GLES30.glGetUniformLocation(program, "u_tex_linear")
            uSrcSize = GLES30.glGetUniformLocation(program, "u_src_size")
            uDstSize = GLES30.glGetUniformLocation(program, "u_dst_size")
            uPreset = GLES30.glGetUniformLocation(program, "u_preset")
            texW = 0
            texH = 0
        }

        override fun onSurfaceChanged(gl: GL10?, width: Int, height: Int) {
            viewW = width.coerceAtLeast(1)
            viewH = height.coerceAtLeast(1)
        }

        override fun onDrawFrame(gl: GL10?) {
            GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT)
            val w: Int
            val h: Int
            synchronized(lock) {
                if (!hasFrame) return
                w = srcW
                h = srcH
                GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
                GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, texId)
                pendingBuffer.position(0)
                if (w != texW || h != texH) {
                    GLES30.glTexImage2D(
                        GLES30.GL_TEXTURE_2D,
                        0,
                        GLES30.GL_RGBA,
                        w,
                        h,
                        0,
                        GLES30.GL_RGBA,
                        GLES30.GL_UNSIGNED_BYTE,
                        pendingBuffer
                    )
                    texW = w
                    texH = h
                } else {
                    GLES30.glTexSubImage2D(
                        GLES30.GL_TEXTURE_2D,
                        0,
                        0,
                        0,
                        w,
                        h,
                        GLES30.GL_RGBA,
                        GLES30.GL_UNSIGNED_BYTE,
                        pendingBuffer
                    )
                }
            }

            val dstW: Int
            val dstH: Int
            if (integerScale) {
                val scale = (viewW / w).coerceAtMost(viewH / h).coerceAtLeast(1)
                dstW = w * scale
                dstH = h * scale
            } else {
                val ratio = (viewW.toFloat() / w).coerceAtMost(viewH.toFloat() / h)
                dstW = (w * ratio).toInt().coerceAtLeast(1)
                dstH = (h * ratio).toInt().coerceAtLeast(1)
            }
            val vpX = (viewW - dstW) / 2
            val vpY = (viewH - dstH) / 2

            GLES30.glViewport(vpX, vpY, dstW, dstH)
            GLES30.glActiveTexture(GLES30.GL_TEXTURE1)
            GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, texId)
            GLES30.glBindSampler(0, sampNearest)
            GLES30.glBindSampler(1, sampLinear)

            GLES30.glUseProgram(program)
            GLES30.glBindVertexArray(vao[0])
            GLES30.glUniform1i(uTexNearest, 0)
            GLES30.glUniform1i(uTexLinear, 1)
            GLES30.glUniform2f(uSrcSize, w.toFloat(), h.toFloat())
            GLES30.glUniform2f(uDstSize, dstW.toFloat(), dstH.toFloat())
            GLES30.glUniform1i(uPreset, shaderPreset)
            GLES30.glDrawArrays(GLES30.GL_TRIANGLES, 0, 6)
        }

        private fun compileShader(type: Int, src: String): Int {
            val shader = GLES30.glCreateShader(type)
            GLES30.glShaderSource(shader, src)
            GLES30.glCompileShader(shader)
            return shader
        }
    }

    companion object {
        private const val VERT_SRC = """#version 300 es
precision highp float;
out vec2 v_uv;
void main() {
    vec2 positions[6] = vec2[6](
        vec2(-1.0, -1.0),
        vec2( 1.0, -1.0),
        vec2(-1.0,  1.0),
        vec2(-1.0,  1.0),
        vec2( 1.0, -1.0),
        vec2( 1.0,  1.0)
    );
    vec2 uvs[6] = vec2[6](
        vec2(0.0, 1.0),
        vec2(1.0, 1.0),
        vec2(0.0, 0.0),
        vec2(0.0, 0.0),
        vec2(1.0, 1.0),
        vec2(1.0, 0.0)
    );
    gl_Position = vec4(positions[gl_VertexID], 0.0, 1.0);
    v_uv = uvs[gl_VertexID];
}
"""

        private const val FRAG_SRC = """#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_tex_nearest;
uniform sampler2D u_tex_linear;
uniform vec2 u_src_size;
uniform vec2 u_dst_size;
uniform int u_preset;
out vec4 frag_color;

void main() {
    vec2 px = v_uv * u_src_size;
    vec2 cell = fract(px);
    vec2 texel = vec2(1.0) / u_src_size;
    vec3 base = texture(u_tex_nearest, v_uv).rgb;

    if (u_preset == 1) {
        float edge_x = smoothstep(0.0, 0.14, cell.x) * (1.0 - smoothstep(0.86, 1.0, cell.x));
        float edge_y = smoothstep(0.0, 0.14, cell.y) * (1.0 - smoothstep(0.86, 1.0, cell.y));
        float dot_mask = mix(0.76, 1.04, edge_x * edge_y);
        vec3 glow = (
            texture(u_tex_linear, v_uv + vec2( texel.x, 0.0)).rgb +
            texture(u_tex_linear, v_uv + vec2(-texel.x, 0.0)).rgb +
            texture(u_tex_linear, v_uv + vec2(0.0,  texel.y)).rgb +
            texture(u_tex_linear, v_uv + vec2(0.0, -texel.y)).rgb
        ) * 0.25;
        frag_color = vec4(clamp(base * dot_mask + glow * 0.12, 0.0, 1.0), 1.0);
        return;
    }

    if (u_preset == 2) {
        vec3 bleed_l = texture(u_tex_nearest, v_uv - vec2(texel.x, 0.0)).rgb;
        vec3 bleed_r = texture(u_tex_nearest, v_uv + vec2(texel.x, 0.0)).rgb;
        vec3 blended = base * 0.84 + (bleed_l + bleed_r) * 0.08;
        float sub = cell.x * 3.0;
        vec3 mask = sub < 1.0
            ? vec3(1.12, 0.84, 0.84)
            : (sub < 2.0 ? vec3(0.84, 1.12, 0.84) : vec3(0.84, 0.84, 1.12));
        float row_gap = mix(0.84, 1.0, smoothstep(0.0, 0.12, cell.y) * (1.0 - smoothstep(0.88, 1.0, cell.y)));
        frag_color = vec4(clamp(blended * mask * row_gap, 0.0, 1.0), 1.0);
        return;
    }

    if (u_preset == 3) {
        float scan = 0.82 + 0.18 * cos((cell.y - 0.5) * 6.2831853);
        float sub = fract(v_uv.x * u_dst_size.x / 3.0);
        vec3 grille = sub < 0.333
            ? vec3(1.08, 0.90, 0.90)
            : (sub < 0.666 ? vec3(0.90, 1.08, 0.90) : vec3(0.90, 0.90, 1.08));
        vec3 bloom = texture(u_tex_linear, v_uv).rgb;
        vec2 centered = v_uv - vec2(0.5);
        float vig = clamp(1.0 - dot(centered, centered) * 0.25, 0.80, 1.0);
        frag_color = vec4(clamp((base * 0.86 + bloom * 0.16) * scan * grille * vig, 0.0, 1.0), 1.0);
        return;
    }

    frag_color = vec4(base, 1.0);
}
"""
    }
}
