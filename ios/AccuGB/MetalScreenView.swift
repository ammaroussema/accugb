import MetalKit
import SwiftUI

private struct ShaderUniforms {
    var srcSize: SIMD2<Float>
    var dstSize: SIMD2<Float>
    var preset: Int32
    var pad: Int32
}

struct MetalScreenView: UIViewRepresentable {
    let engine: EmulatorEngine

    func makeCoordinator() -> Renderer {
        Renderer(engine: engine)
    }

    func makeUIView(context: Context) -> MTKView {
        let view = MTKView()
        view.device = MTLCreateSystemDefaultDevice()
        view.colorPixelFormat = .bgra8Unorm
        view.clearColor = MTLClearColor(red: 0.08, green: 0.08, blue: 0.08, alpha: 1.0)
        view.framebufferOnly = true
        view.preferredFramesPerSecond = 60
        view.delegate = context.coordinator
        context.coordinator.setup(device: view.device)
        return view
    }

    func updateUIView(_ uiView: MTKView, context: Context) {}

    final class Renderer: NSObject, MTKViewDelegate {
        private let engine: EmulatorEngine
        private var queue: MTLCommandQueue?
        private var pipeline: MTLRenderPipelineState?
        private var texture: MTLTexture?
        private var texW = 0
        private var texH = 0
        private var pixels = [UInt8](repeating: 0, count: 256 * 224 * 4)
        private var lastGen: UInt64 = 0

        init(engine: EmulatorEngine) {
            self.engine = engine
        }

        func setup(device: MTLDevice?) {
            guard let device = device else { return }
            queue = device.makeCommandQueue()
            guard let library = device.makeDefaultLibrary(),
                  let vs = library.makeFunction(name: "vs_main"),
                  let fs = library.makeFunction(name: "fs_main") else { return }
            let desc = MTLRenderPipelineDescriptor()
            desc.vertexFunction = vs
            desc.fragmentFunction = fs
            desc.colorAttachments[0].pixelFormat = .bgra8Unorm
            pipeline = try? device.makeRenderPipelineState(descriptor: desc)
        }

        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}

        func draw(in view: MTKView) {
            guard let device = view.device,
                  let queue = queue,
                  let pipeline = pipeline,
                  let drawable = view.currentDrawable,
                  let rpd = view.currentRenderPassDescriptor else { return }

            let (w, h, updated) = engine.copyLatestFrame(into: &pixels, lastGen: &lastGen)
            if updated && w > 0 && h > 0 {
                if texture == nil || texW != w || texH != h {
                    let td = MTLTextureDescriptor.texture2DDescriptor(
                        pixelFormat: .rgba8Unorm,
                        width: w,
                        height: h,
                        mipmapped: false
                    )
                    td.usage = [.shaderRead]
                    texture = device.makeTexture(descriptor: td)
                    texW = w
                    texH = h
                }
                if let texture = texture {
                    let region = MTLRegionMake2D(0, 0, w, h)
                    pixels.withUnsafeBytes { raw in
                        if let base = raw.baseAddress {
                            texture.replace(region: region, mipmapLevel: 0, withBytes: base, bytesPerRow: w * 4)
                        }
                    }
                }
            }

            guard let cmd = queue.makeCommandBuffer(),
                  let enc = cmd.makeRenderCommandEncoder(descriptor: rpd) else { return }

            if let texture = texture {
                let vw = Double(view.drawableSize.width)
                let vh = Double(view.drawableSize.height)
                let dstW: Double
                let dstH: Double
                if engine.integerScale {
                    let scale = max(1.0, min(floor(vw / Double(texW)), floor(vh / Double(texH))))
                    dstW = Double(texW) * scale
                    dstH = Double(texH) * scale
                } else {
                    let ratio = min(vw / Double(texW), vh / Double(texH))
                    dstW = max(1.0, Double(texW) * ratio)
                    dstH = max(1.0, Double(texH) * ratio)
                }
                let vpX = (vw - dstW) * 0.5
                let vpY = (vh - dstH) * 0.5
                enc.setViewport(MTLViewport(originX: vpX, originY: vpY, width: dstW, height: dstH, znear: 0, zfar: 1))
                enc.setRenderPipelineState(pipeline)
                enc.setFragmentTexture(texture, index: 0)
                var uniforms = ShaderUniforms(
                    srcSize: SIMD2<Float>(Float(texW), Float(texH)),
                    dstSize: SIMD2<Float>(Float(dstW), Float(dstH)),
                    preset: Int32(engine.shaderPreset),
                    pad: 0
                )
                enc.setFragmentBytes(&uniforms, length: MemoryLayout<ShaderUniforms>.stride, index: 0)
                enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 6)
            }

            enc.endEncoding()
            cmd.present(drawable)
            cmd.commit()
        }
    }
}
