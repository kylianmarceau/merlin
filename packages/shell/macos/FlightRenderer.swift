import Foundation
import MetalKit

struct FlightFrame {
  var viewport: SIMD4<Float>           // pixel width, height, film time, wall time
  var pose = SIMD4<Float>.zero         // sculpture yaw, pitch, camera parallax
  var form: Float = 0                  // blend from the mark to the wind-carved ring
  var modelScale = FlightRenderer.sculptureScale
  var step = SIMD4<Float>.zero         // dt, previous wall time, brush count, reset
}

struct FlightStroke {
  var segment: SIMD4<Float>            // endpoints in units of half the window height
  var impulse: SIMD4<Float>            // displacement, strength, contact radius
}

/// The live view and movie exporter run the same persistent GPU simulation.
final class FlightRenderer {
  static let duration = 10.5
  static let sculptureScale: Float = 0.67
  let queue: MTLCommandQueue
  private let grains: MTLBuffer
  private let motion: MTLBuffer
  private let environment: FlightLandscape
  private let outline, contour: MTLTexture
  private let flow, transported, pressure, temporaryPressure: MTLTexture
  private let density, baseDensity: MTLBuffer
  private let redistribution: MTLTexture
  private let countGrains, densityGradient: MTLComputePipelineState
  private let transport, relax, project: MTLComputePipelineState
  private var formBlend: Float = 0
  private let integrate: MTLComputePipelineState
  private let sculpture: MTLRenderPipelineState
  private var previous: SIMD4<Float>?
  private var lastBrush = -Double.infinity

  init(device: MTLDevice, resources: URL) throws {
    let environment = try FlightLandscape(device: device, resources: resources)
    self.environment = environment
    let bytes = try Data(contentsOf: resources.appendingPathComponent("MerlinFlight.grains"), options: .mappedIfSafe)
    let library = environment.library
    guard !bytes.isEmpty, bytes.count.isMultiple(of: 16),
          let buffer = bytes.withUnsafeBytes({ raw in
            device.makeBuffer(bytes: raw.baseAddress!, length: raw.count, options: .storageModeShared)
          }), let state = device.makeBuffer(length: bytes.count * 2, options: .storageModePrivate),
          let advance = library.makeFunction(name: "advect"),
          let queue = device.makeCommandQueue() else { throw CocoaError(.fileReadCorruptFile) }
    grains = buffer
    motion = state
    self.queue = queue
    integrate = try device.makeComputePipelineState(function: advance)
    let field = try Data(contentsOf: resources.appendingPathComponent("MerlinFlight.sdf"))
    let size = Int(sqrt(Double(field.count / 8)))
    guard size > 1, size * size * 8 == field.count else { throw CocoaError(.fileReadCorruptFile) }
    let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba16Float, width: size, height: size, mipmapped: false)
    desc.storageMode = .shared
    desc.usage = .shaderRead
    guard let shape = device.makeTexture(descriptor: desc) else { throw CocoaError(.coderInvalidValue) }
    field.withUnsafeBytes { shape.replace(region: MTLRegionMake2D(0, 0, size, size), mipmapLevel: 0,
      withBytes: $0.baseAddress!, bytesPerRow: size * 8) }
    outline = shape
    let path = try Data(contentsOf: resources.appendingPathComponent("MerlinFlight.contour"))
    let samples = path.count / 16
    guard samples >= 2, path.count == samples * 16 else { throw CocoaError(.fileReadCorruptFile) }
    let pathDesc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba16Float, width: samples, height: 2, mipmapped: false)
    pathDesc.storageMode = .shared
    pathDesc.usage = .shaderRead
    guard let curves = device.makeTexture(descriptor: pathDesc) else { throw CocoaError(.coderInvalidValue) }
    path.withUnsafeBytes { curves.replace(region: MTLRegionMake2D(0, 0, samples, 2), mipmapLevel: 0,
      withBytes: $0.baseAddress!, bytesPerRow: samples * 8) }
    contour = curves

    func grid(_ format: MTLPixelFormat) throws -> MTLTexture {
      let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: 128, height: 128, mipmapped: false)
      desc.storageMode = .private
      desc.usage = [.shaderRead, .shaderWrite]
      guard let texture = device.makeTexture(descriptor: desc) else { throw CocoaError(.coderInvalidValue) }
      return texture
    }
    flow = try grid(.rg16Float)
    transported = try grid(.rg16Float)
    pressure = try grid(.r16Float)
    temporaryPressure = try grid(.r16Float)
    func kernel(_ name: String) throws -> MTLComputePipelineState {
      guard let function = library.makeFunction(name: name) else { throw CocoaError(.fileReadCorruptFile) }
      return try device.makeComputePipelineState(function: function)
    }
    let cells = MTLSize(width: 64, height: 48, depth: 40)
    let gridBytes = cells.width * cells.height * cells.depth * MemoryLayout<UInt32>.stride
    let gridDesc = MTLTextureDescriptor()
    gridDesc.textureType = .type3D
    gridDesc.pixelFormat = .rgba16Float
    gridDesc.width = cells.width
    gridDesc.height = cells.height
    gridDesc.depth = cells.depth
    gridDesc.storageMode = .private
    gridDesc.usage = [.shaderRead, .shaderWrite]
    guard let counts = device.makeBuffer(length: gridBytes, options: .storageModePrivate),
          let base = device.makeBuffer(length: gridBytes, options: .storageModePrivate),
          let gradient = device.makeTexture(descriptor: gridDesc) else { throw CocoaError(.coderInvalidValue) }
    density = counts
    baseDensity = base
    redistribution = gradient
    countGrains = try kernel("countCells")
    densityGradient = try kernel("densityGradient")
    transport = try kernel("transportWake")
    relax = try kernel("solvePressure")
    project = try kernel("projectWake")

    sculpture = try FlightLandscape.pipeline(device, library, "grainVertex", "crystalLight")
  }

  func encode(_ command: MTLCommandBuffer, pass: MTLRenderPassDescriptor, frame: FlightFrame, strokes: [FlightStroke], terrainOnly: Bool = false) {
    if terrainOnly {
      if let encoder = environment.begin(command, pass: pass, frame: frame) {
        environment.drawDust(encoder, frame: frame)
        encoder.endEncoding()
      }
      return
    }
    var f = frame
    let film = f.viewport.z, now = f.viewport.w
    let dt = max(0, min(0.08, now - (previous?.w ?? now)))
    let lastFilm = previous?.z ?? film
    var brushes = strokes
    if !brushes.isEmpty { lastBrush = Double(now) }
    // One glancing sweep in the unattended cut demonstrates the same brush as the cursor.
    let sweepStart: Float = 7.08, sweepLength: Float = 0.75
    if Double(now) - lastBrush > 2, film > sweepStart, lastFilm < sweepStart+sweepLength, film > lastFilm {
      func point(_ t: Float) -> SIMD2<Float> {
        let u = max(0,min(1,(t-sweepStart)/sweepLength))
        return SIMD2(-0.10 - 0.87*u, 0.19 + 0.17*u + 0.065*sin(u * .pi)) * f.modelScale
      }
      let a = point(lastFilm), b = point(film), delta = b-a
      brushes.append(FlightStroke(segment: SIMD4(a.x,a.y,b.x,b.y), impulse: SIMD4(delta.x,delta.y,0.78,0.15 * f.modelScale)))
    }
    f.step = SIMD4(dt,previous?.w ?? now,Float(brushes.count),previous == nil ? 1 : 0)
    let count = grains.length / 16
    guard let clear = command.makeBlitCommandEncoder() else { return }
    clear.fill(buffer: density, range: 0..<density.length, value: 0)
    if previous == nil { clear.fill(buffer: baseDensity, range: 0..<baseDensity.length, value: 0) }
    clear.endEncoding()
    guard let compute = command.makeComputeCommandEncoder() else { return }
    formBlend += (frame.form - formBlend) * (1 - exp(-dt * 4))
    f.form = formBlend
    compute.setBuffer(grains, offset: 0, index: 0)
    compute.setBuffer(motion, offset: 0, index: 1)
    compute.setBytes(&f, length: MemoryLayout<FlightFrame>.stride, index: 2)
    if brushes.isEmpty {
      var empty = FlightStroke(segment: .zero, impulse: .zero)
      compute.setBytes(&empty, length: MemoryLayout<FlightStroke>.stride, index: 3)
    } else {
      brushes.withUnsafeBytes { compute.setBytes($0.baseAddress!, length: $0.count, index: 3) }
    }
    let gridSize = MTLSize(width: flow.width, height: flow.height, depth: 1)
    func solve(_ stage: MTLComputePipelineState, _ input: MTLTexture, _ output: MTLTexture) {
      compute.setComputePipelineState(stage)
      compute.setTexture(input, index: 0)
      compute.setTexture(output, index: 1)
      compute.dispatchThreads(gridSize, threadsPerThreadgroup: MTLSize(width: 8, height: 8, depth: 1))
      compute.memoryBarrier(scope: .textures)
    }
    solve(transport, flow, transported)
    compute.setTexture(transported, index: 2)
    solve(relax, pressure, temporaryPressure)
    solve(relax, temporaryPressure, pressure)
    compute.setTexture(pressure, index: 2)
    solve(project, transported, flow)
    compute.setBuffer(density, offset: 0, index: 4)
    compute.setBuffer(baseDensity, offset: 0, index: 5)
    compute.setComputePipelineState(countGrains)
    compute.dispatchThreads(MTLSize(width: count, height: 1, depth: 1),
      threadsPerThreadgroup: MTLSize(width: countGrains.threadExecutionWidth * 4, height: 1, depth: 1))
    compute.memoryBarrier(scope: .buffers)
    compute.setTexture(redistribution, index: 3)
    compute.setComputePipelineState(densityGradient)
    compute.dispatchThreads(MTLSize(width: redistribution.width, height: redistribution.height, depth: redistribution.depth),
      threadsPerThreadgroup: MTLSize(width: 4, height: 4, depth: 4))
    compute.memoryBarrier(scope: .textures)
    compute.setTexture(flow, index: 0)
    compute.setTexture(outline, index: 1)
    compute.setTexture(contour, index: 2)
    compute.setComputePipelineState(integrate)
    compute.dispatchThreads(MTLSize(width: count,height: 1,depth: 1),
      threadsPerThreadgroup: MTLSize(width: integrate.threadExecutionWidth * 4,height: 1,depth: 1))
    compute.endEncoding()
    previous = f.viewport

    guard let encoder = environment.begin(command, pass: pass, frame: f) else { return }
    encoder.setRenderPipelineState(sculpture)
    encoder.setVertexTexture(outline, index: 1)
    encoder.setVertexTexture(contour, index: 2)
    encoder.setVertexBuffer(grains, offset: 0, index: 0)
    encoder.setVertexBuffer(motion, offset: 0, index: 1)
    encoder.setVertexBytes(&f, length: MemoryLayout<FlightFrame>.stride, index: 2)
    encoder.drawPrimitives(type: .point, vertexStart: 0, vertexCount: count)
    environment.drawDust(encoder, frame: f)
    encoder.endEncoding()
  }
}

// The opening film and its offline export share the original snowfield.
final class FlightLandscape {
  let library: MTLLibrary
  private let terrain: MTLBuffer
  private let snow, ridge: MTLTexture
  private let room, landscape, spindrift, dust: MTLRenderPipelineState
  private let depth, readOnlyDepth: MTLDepthStencilState

  init(device: MTLDevice, resources: URL) throws {
    let source = try String(contentsOf: resources.appendingPathComponent("MerlinFlight.msl"), encoding: .utf8)
    library = try device.makeLibrary(source: source, options: nil)
    let loader = MTKTextureLoader(device: device)
    func image(_ name: String) throws -> MTLTexture {
      try loader.newTexture(URL: resources.appendingPathComponent(name),
        options: [.SRGB: false, .generateMipmaps: true, .origin: MTKTextureLoader.Origin.topLeft])
    }
    snow = try image("MerlinFlight.jpg")
    ridge = try image("MerlinFlight.ridge.jpg")
    let mesh = try Data(contentsOf: resources.appendingPathComponent("MerlinFlight.terrain"))
    guard !mesh.isEmpty, mesh.count.isMultiple(of: 72),
          let land = mesh.withUnsafeBytes({ device.makeBuffer(bytes: $0.baseAddress!, length: $0.count, options: .storageModeShared) })
    else { throw CocoaError(.fileReadCorruptFile) }
    terrain = land
    room = try Self.pipeline(device, library, "roomVertex", "roomLight")
    landscape = try Self.pipeline(device, library, "snowfieldVertex", "snowfieldLight")
    spindrift = try Self.pipeline(device, library, "spindriftVertex", "spindriftLight", translucent: true)
    dust = try Self.pipeline(device, library, "dustVertex", "dustLight", translucent: true)
    let descriptor = MTLDepthStencilDescriptor()
    descriptor.depthCompareFunction = .less
    descriptor.isDepthWriteEnabled = true
    guard let depth = device.makeDepthStencilState(descriptor: descriptor) else { throw CocoaError(.coderInvalidValue) }
    self.depth = depth
    descriptor.isDepthWriteEnabled = false
    guard let readOnlyDepth = device.makeDepthStencilState(descriptor: descriptor) else { throw CocoaError(.coderInvalidValue) }
    self.readOnlyDepth = readOnlyDepth
  }
  static func pipeline(_ device: MTLDevice, _ library: MTLLibrary, _ vertex: String, _ fragment: String,
                       translucent: Bool = false) throws -> MTLRenderPipelineState {
    let descriptor = MTLRenderPipelineDescriptor()
    descriptor.vertexFunction = library.makeFunction(name: vertex)
    descriptor.fragmentFunction = library.makeFunction(name: fragment)
    descriptor.colorAttachments[0].pixelFormat = .bgra8Unorm
    if translucent, let color = descriptor.colorAttachments[0] {
      color.isBlendingEnabled = true
      color.sourceRGBBlendFactor = .sourceAlpha
      color.destinationRGBBlendFactor = .oneMinusSourceAlpha
      color.sourceAlphaBlendFactor = .one
      color.destinationAlphaBlendFactor = .oneMinusSourceAlpha
    }
    descriptor.depthAttachmentPixelFormat = .depth32Float
    return try device.makeRenderPipelineState(descriptor: descriptor)
  }

  func begin(_ command: MTLCommandBuffer, pass: MTLRenderPassDescriptor, frame: FlightFrame) -> MTLRenderCommandEncoder? {
    var f = frame
    guard let encoder = command.makeRenderCommandEncoder(descriptor: pass) else { return nil }
    encoder.setRenderPipelineState(room)
    encoder.setFragmentBytes(&f, length: MemoryLayout<FlightFrame>.stride, index: 0)
    encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    encoder.setDepthStencilState(depth)
    encoder.setRenderPipelineState(landscape)
    encoder.setVertexBuffer(terrain, offset: 0, index: 0)
    encoder.setVertexBytes(&f, length: MemoryLayout<FlightFrame>.stride, index: 2)
    encoder.setFragmentTexture(snow, index: 0)
    encoder.setFragmentTexture(ridge, index: 1)
    encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: terrain.length / 24)
    var triangles = UInt32(terrain.length / 72)
    encoder.setDepthStencilState(readOnlyDepth)
    encoder.setRenderPipelineState(spindrift)
    encoder.setVertexBytes(&triangles, length: MemoryLayout<UInt32>.size, index: 1)
    encoder.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4, instanceCount: 1800)
    encoder.setDepthStencilState(depth)
    return encoder
  }

  func drawDust(_ encoder: MTLRenderCommandEncoder, frame: FlightFrame) {
    var f = frame
    encoder.setDepthStencilState(readOnlyDepth)
    encoder.setRenderPipelineState(dust)
    encoder.setVertexBytes(&f, length: MemoryLayout<FlightFrame>.stride, index: 2)
    encoder.drawPrimitives(type: .point, vertexStart: 0, vertexCount: 640)
  }
}
