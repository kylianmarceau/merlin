// Raw BGRA export. A still is warmed up from the first frame of the sequence.
import Foundation
import Metal

@main enum Export {
  static func main() throws {
    let args = CommandLine.arguments
    let width = Int(args[1])!, height = Int(args[2])!, fps = 60
    let device = MTLCreateSystemDefaultDevice()!
    let resources = URL(fileURLWithPath: "packages/shell/macos/Onboarding")
    func texture(_ format: MTLPixelFormat, _ storage: MTLStorageMode) -> MTLTexture {
      let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: width, height: height, mipmapped: false)
      desc.usage = .renderTarget
      desc.storageMode = storage
      return device.makeTexture(descriptor: desc)!
    }
    let color = texture(.bgra8Unorm, .shared)
    if args.dropFirst(3).first == "mist" {
      let dissolve = try PageDissolve(device: device, shader: resources.appendingPathComponent("PageDissolve.msl"))
      let empty = device.makeTexture(descriptor: MTLTextureDescriptor.texture2DDescriptor(
        pixelFormat: .bgra8Unorm, width: 1, height: 1, mipmapped: false))!
      let command = dissolve.queue.makeCommandBuffer()!
      dissolve.draw(command, target: color, from: empty, to: empty, progress: 0, backgroundOnly: true)
      command.commit()
      command.waitUntilCompleted()
      if let error = command.error { throw error }
      try writePixels(color)
      return
    }
    let renderer = try FlightRenderer(device: device, resources: resources)
    let depth = texture(.depth32Float, .private)
    let pass = MTLRenderPassDescriptor()
    pass.colorAttachments[0].texture = color
    pass.colorAttachments[0].loadAction = .dontCare
    pass.colorAttachments[0].storeAction = .store
    pass.depthAttachment.texture = depth
    pass.depthAttachment.loadAction = .clear
    pass.depthAttachment.storeAction = .dontCare
    let still = args.count > 3 ? Float(args[3]) : nil
    let terrainOnly = args.dropFirst(4).first == "terrain"
    let count = terrainOnly ? 1 : still.map { Int(($0*Float(fps)).rounded())+1 } ?? Int(FlightRenderer.duration * Double(fps))
    for i in 0..<count {
      try autoreleasepool {
        let command = renderer.queue.makeCommandBuffer()!
        let t = terrainOnly ? (still ?? 0) : Float(i)/Float(fps)
        let gesture = args.dropFirst(4).first
        let form: Float = gesture == "swipe" && t >= 4.3 ? 1 : 0
        let frame = FlightFrame(viewport: SIMD4(Float(width),Float(height),t,t), form: form)
        var strokes: [FlightStroke] = []
        if (gesture == "drag" || gesture == "swipe"), t >= 4, t < 4 + 13.0/30.0 {
          let a = -0.8 + (t-4)*2.85
          let dx = 2.85/Float(fps), dy = 0.15/Float(fps)
          let scale = frame.modelScale
          strokes = [FlightStroke(segment: SIMD4(a,0.14,a+dx,0.14+dy) * scale,
                                  impulse: SIMD4(dx*scale,dy*scale,1.2,0.22*scale))]
        }
        renderer.encode(command, pass: pass, frame: frame, strokes: strokes, terrainOnly: terrainOnly)
        command.commit()
        command.waitUntilCompleted()
        if let error = command.error { throw error }
        guard still == nil || i == count-1 else { return }
        try writePixels(color)
      }
    }
  }

  static func writePixels(_ texture: MTLTexture) throws {
    let width = texture.width, height = texture.height
    var pixels = Data(count: width * height * 4)
    pixels.withUnsafeMutableBytes { raw in
      texture.getBytes(raw.baseAddress!, bytesPerRow: width*4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
    }
    try FileHandle.standardOutput.write(contentsOf: pixels)
  }
}
