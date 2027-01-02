const VERT_SRC = `#version 300 es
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
`;

const FRAG_SRC = `#version 300 es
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
`;

function compileShader(gl, type, source) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
        gl.deleteShader(shader);
        return null;
    }
    return shader;
}

export class WebGlShaderRenderer {
    constructor(canvas) {
        this.canvas = canvas;
        const gl = canvas.getContext("webgl2", {
            alpha: false,
            antialias: false,
            preserveDrawingBuffer: true,
        });
        if (!gl) {
            this.gl = null;
            return;
        }
        const vs = compileShader(gl, gl.VERTEX_SHADER, VERT_SRC);
        const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
        if (!vs || !fs) {
            this.gl = null;
            return;
        }
        const prog = gl.createProgram();
        gl.attachShader(prog, vs);
        gl.attachShader(prog, fs);
        gl.linkProgram(prog);
        gl.deleteShader(vs);
        gl.deleteShader(fs);
        if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
            gl.deleteProgram(prog);
            this.gl = null;
            return;
        }

        this.gl = gl;
        this.prog = prog;
        this.vao = gl.createVertexArray();
        this.tex = gl.createTexture();
        this.sampNearest = gl.createSampler();
        this.sampLinear = gl.createSampler();
        this.texW = 0;
        this.texH = 0;

        gl.bindTexture(gl.TEXTURE_2D, this.tex);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

        gl.samplerParameteri(this.sampNearest, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.samplerParameteri(this.sampNearest, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.samplerParameteri(this.sampNearest, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.samplerParameteri(this.sampNearest, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

        gl.samplerParameteri(this.sampLinear, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
        gl.samplerParameteri(this.sampLinear, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
        gl.samplerParameteri(this.sampLinear, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.samplerParameteri(this.sampLinear, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

        this.uTexNearest = gl.getUniformLocation(prog, "u_tex_nearest");
        this.uTexLinear = gl.getUniformLocation(prog, "u_tex_linear");
        this.uSrcSize = gl.getUniformLocation(prog, "u_src_size");
        this.uDstSize = gl.getUniformLocation(prog, "u_dst_size");
        this.uPreset = gl.getUniformLocation(prog, "u_preset");
    }

    get available() {
        return this.gl !== null;
    }

    render(rgba, srcW, srcH, preset) {
        const gl = this.gl;
        if (!gl) {
            return;
        }
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, this.tex);
        if (srcW !== this.texW || srcH !== this.texH) {
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, srcW, srcH, 0, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
            this.texW = srcW;
            this.texH = srcH;
        } else {
            gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, srcW, srcH, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
        }

        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, this.tex);

        gl.bindSampler(0, this.sampNearest);
        gl.bindSampler(1, this.sampLinear);

        gl.viewport(0, 0, this.canvas.width, this.canvas.height);
        gl.useProgram(this.prog);
        gl.bindVertexArray(this.vao);
        gl.uniform1i(this.uTexNearest, 0);
        gl.uniform1i(this.uTexLinear, 1);
        gl.uniform2f(this.uSrcSize, srcW, srcH);
        gl.uniform2f(this.uDstSize, this.canvas.width, this.canvas.height);
        gl.uniform1i(this.uPreset, preset);
        gl.drawArrays(gl.TRIANGLES, 0, 6);
    }
}
