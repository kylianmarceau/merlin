import Metal

/// Renders the two real page images across one scrubbable boundary.
final class PageDissolve {
  let device: MTLDevice
  let queue: MTLCommandQueue
  private let pipeline: MTLRenderPipelineState

  init(device: MTLDevice, shader: URL) throws {
    self.device = device
    guard let queue = device.makeCommandQueue() else { throw CocoaError(.coderInvalidValue) }
    self.queue = queue
    let source = try String(contentsOf: shader, encoding: .utf8)
    let library = try device.makeLibrary(source: source, options: nil)
    let descriptor = MTLRenderPipelineDescriptor()
    descriptor.vertexFunction = library.makeFunction(name: "pageVertex")
    descriptor.fragmentFunction = library.makeFunction(name: "pageDissolve")
    descriptor.colorAttachments[0].pixelFormat = .bgra8Unorm
    pipeline = try device.makeRenderPipelineState(descriptor: descriptor)
  }

  func draw(_ command: MTLCommandBuffer, target: MTLTexture, from: MTLTexture, to: MTLTexture,
            progress: Float, backgroundOnly: Bool = false) {
    let pass = MTLRenderPassDescriptor()
    pass.colorAttachments[0].texture = target
    pass.colorAttachments[0].loadAction = .dontCare
    pass.colorAttachments[0].storeAction = .store
    guard let draw = command.makeRenderCommandEncoder(descriptor: pass) else { return }
    var options = SIMD4<Float>(progress, backgroundOnly ? -1 : 1, 0, 0)
    draw.setRenderPipelineState(pipeline)
    draw.setFragmentBytes(&options, length: MemoryLayout.size(ofValue: options), index: 0)
    draw.setFragmentTexture(from, index: 0)
    draw.setFragmentTexture(to, index: 1)
    draw.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    draw.endEncoding()
  }
}
