import Foundation
import MetalKit

struct FlightFrame {
  var viewport: SIMD4<Float>           // pixel width, height, film time, wall time
  var pose = SIMD4<Float>.zero         // sculpture yaw, pitch, camera parallax
  var form: Float = 0                  // blend from the mark to the wind-carved ring
  var modelScale = FlightRenderer.sculptureScale
  var projection: UInt32 = 0           // film, close material study, wide material study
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
  private let integrate, groundContact: MTLComputePipelineState
  private let sculpture: MTLRenderPipelineState
  private let shadowCaster: MTLRenderPipelineState
  private let shadow: MTLTexture
  private var previous: SIMD4<Float>?
  private var lastBrush = -Double.infinity

  init(device: MTLDevice, resources: URL) throws {
    let environment = try FlightLandscape(device: device, resources: resources)
    self.environment = environment
    let bytes = try Data(contentsOf: resources.appendingPathComponent("MerlinFlight.grains"), options: .mappedIfSafe)
    let library = environment.library
    let motionStride = 64  // Metal Motion: three float4s and a float2, aligned to 16 bytes
    guard !bytes.isEmpty, bytes.count.isMultiple(of: 16),
          let buffer = bytes.withUnsafeBytes({ raw in
            device.makeBuffer(bytes: raw.baseAddress!, length: raw.count, options: .storageModeShared)
          }), let state = device.makeBuffer(length: bytes.count / 16 * motionStride, options: .storageModePrivate),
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
    groundContact = try kernel("resolveGroundContact")
    countGrains = try kernel("countCells")
    densityGradient = try kernel("densityGradient")
    transport = try kernel("transportWake")
    relax = try kernel("solvePressure")
    project = try kernel("projectWake")

    sculpture = try FlightLandscape.pipeline(device, library, "grainVertex", "crystalLight", translucent: true)
    // The falcon's shadow: its grains seen from the sun, summed.
    let caster = MTLRenderPipelineDescriptor()
    caster.vertexFunction = library.makeFunction(name: "grainShadowVertex")
    caster.fragmentFunction = library.makeFunction(name: "grainShadowLight")
    caster.colorAttachments[0].pixelFormat = .r16Float
    caster.colorAttachments[0].isBlendingEnabled = true
    caster.colorAttachments[0].sourceRGBBlendFactor = .one
    caster.colorAttachments[0].destinationRGBBlendFactor = .one
    shadowCaster = try device.makeRenderPipelineState(descriptor: caster)
    let shadowDesc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .r16Float, width: 1024, height: 1024, mipmapped: false)
    shadowDesc.storageMode = .private
    shadowDesc.usage = [.renderTarget, .shaderRead]
    guard let shadowMap = device.makeTexture(descriptor: shadowDesc) else { throw CocoaError(.coderInvalidValue) }
    shadow = shadowMap
  }

  func encode(_ command: MTLCommandBuffer, pass: MTLRenderPassDescriptor, frame: FlightFrame, strokes: [FlightStroke], terrainOnly: Bool = false) {
    if terrainOnly {
      if let encoder = environment.begin(command, pass: pass, frame: frame, shadow: nil) {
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
    // Cross the body and clear the beak so the unattended cut shows the
    // brush releasing the grains and the silhouette closing behind it.
    let sweepStart: Float = 7.08, sweepLength: Float = 0.47
    if Double(now) - lastBrush > 2, film > sweepStart, lastFilm < sweepStart+sweepLength, film > lastFilm {
      func point(_ t: Float) -> SIMD2<Float> {
        let u = max(0,min(1,(t-sweepStart)/sweepLength))
        return SIMD2(-0.50 + 1.62*u, 0.19 + 0.15*u + 0.045*sin(u * .pi)) * f.modelScale
      }
      let a = point(lastFilm), b = point(film), delta = b-a
      brushes.append(FlightStroke(segment: SIMD4(a.x,a.y,b.x,b.y), impulse: SIMD4(delta.x,delta.y,0.93,0.20 * f.modelScale)))
    }
    f.step = SIMD4(dt,previous?.w ?? now,Float(brushes.count),previous == nil ? 1 : 0)
    let count = grains.length / 16
    guard let clear = command.makeBlitCommandEncoder() else { return }
    clear.fill(buffer: density, range: 0..<density.length, value: 0)
    if previous == nil { clear.fill(buffer: baseDensity, range: 0..<baseDensity.length, value: 0) }
    clear.endEncoding()
    guard let compute = command.makeComputeCommandEncoder() else { return }
    if previous == nil { formBlend = frame.form }
    else { formBlend += (frame.form - formBlend) * (1 - exp(-dt * 4)) }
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
    environment.bindGrainGround(compute)
    compute.setComputePipelineState(integrate)
    compute.dispatchThreads(MTLSize(width: count,height: 1,depth: 1),
      threadsPerThreadgroup: MTLSize(width: integrate.threadExecutionWidth * 4,height: 1,depth: 1))
    compute.memoryBarrier(scope: .buffers)
    compute.setComputePipelineState(groundContact)
    compute.dispatchThreads(MTLSize(width: count, height: 1, depth: 1),
      threadsPerThreadgroup: MTLSize(width: groundContact.threadExecutionWidth * 4, height: 1, depth: 1))
    compute.endEncoding()
    previous = f.viewport

    let shadowPass = MTLRenderPassDescriptor()
    shadowPass.colorAttachments[0].texture = shadow
    shadowPass.colorAttachments[0].loadAction = .clear
    shadowPass.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
    shadowPass.colorAttachments[0].storeAction = .store
    if let caster = command.makeRenderCommandEncoder(descriptor: shadowPass) {
      caster.setRenderPipelineState(shadowCaster)
      caster.setVertexBuffer(motion, offset: 0, index: 1)
      caster.setVertexBytes(&f, length: MemoryLayout<FlightFrame>.stride, index: 2)
      environment.bindInfo(caster)
      caster.drawPrimitives(type: .point, vertexStart: 0, vertexCount: count)
      caster.endEncoding()
    }

    guard let encoder = environment.begin(command, pass: pass, frame: f, shadow: shadow) else { return }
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

// The opening film and its offline export share the same landscape: West
// Candor Chasma on Mars, rebuilt each frame in the falcon's own space.
final class FlightLandscape {
  let library: MTLLibrary
  private let relief, canyon, survey, basin, basinLight: MTLTexture
  private var info: [Float]              // TerrainInfo, passed straight to the shaders
  private let indices: MTLBuffer
  private let detail, overview, canyonColour, unlit: MTLTexture
  private let study, studyDepth, wideStudy, wideDepth: MTLTexture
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
    study = try image("MerlinFlight.basin.jpg")
    wideStudy = try image("MerlinFlight.basin-wide.jpg")
    detail = try image("MerlinFlight.jpg")
    overview = try image("MerlinFlight.ridge.jpg")
    canyonColour = try image("MerlinFlight.far.jpg")
    // "MRS2", nine sizes, TerrainInfo, then three LZFSE blocks: HiRISE relief and
    // MOLA canyon heights as planar-predicted residuals (high bytes, then low
    // bytes), and the survey mask.
    let file = try Data(contentsOf: resources.appendingPathComponent("MerlinFlight.terrain"))
    guard file.count > 40, file.prefix(4) == Data("MRS2".utf8) else { throw CocoaError(.fileReadCorruptFile) }
    let sizes = (0..<9).map { k in Int(file.withUnsafeBytes { $0.loadUnaligned(fromByteOffset: 4 + 4*k, as: UInt32.self) }) }
    let (w, h, n, mw, mh, floats) = (sizes[0], sizes[1], sizes[2], sizes[3], sizes[4], sizes[5])
    var offset = 40
    guard floats == 40, file.count >= offset + floats*4 + sizes[6] + sizes[7] + sizes[8] else { throw CocoaError(.fileReadCorruptFile) }
    info = (0..<floats).map { k in file.withUnsafeBytes { $0.loadUnaligned(fromByteOffset: offset + 4*k, as: Float.self) } }
    offset += floats*4
    func block(_ length: Int) throws -> Data {
      defer { offset += length }
      guard let data = try? (file.subdata(in: offset..<offset+length) as NSData).decompressed(using: .lzfse) as Data else {
        throw CocoaError(.fileReadCorruptFile)
      }
      return data
    }
    func heights(_ planes: Data, _ width: Int, _ height: Int) throws -> [UInt16] {
      let count = width*height
      guard planes.count == count*2 else { throw CocoaError(.fileReadCorruptFile) }
      var q = [UInt16](repeating: 0, count: count)
      q.withUnsafeMutableBufferPointer { q in
        planes.withUnsafeBytes { raw in
          let p = raw.bindMemory(to: UInt8.self)
          for j in 0..<height { for i in 0..<width {
            let k = j*width + i
            let residual = Int32(Int16(bitPattern: UInt16(p[k]) << 8 | UInt16(p[count + k])))
            let left = i > 0 ? Int32(q[k-1]) : (j > 0 ? Int32(q[k-width]) : 0)
            let up = j > 0 ? Int32(q[k-width]) : left
            let corner = i > 0 && j > 0 ? Int32(q[k-width-1]) : up
            q[k] = UInt16(truncatingIfNeeded: residual + left + up - corner)
          } }
        }
      }
      return q
    }
    let reliefSamples = try heights(try block(sizes[6]), w, h)
    let canyonSamples = try heights(try block(sizes[7]), n, n)
    let maskSamples = try block(sizes[8])
    guard maskSamples.count == mw*mh else { throw CocoaError(.fileReadCorruptFile) }
    // The anchor's own height, so the falcon's ground sits at its world height.
    func sample(_ q: [UInt16], _ width: Int, _ height: Int, _ x: Float, _ y: Float) -> Float {
      let u = x - 0.5, v = y - 0.5, i = Int(floor(u)), j = Int(floor(v)), tx = u - floor(u), ty = v - floor(v)
      func at(_ a: Int, _ b: Int) -> Float { Float(q[min(height-1, max(0, b))*width + min(width-1, max(0, a))])/65535 }
      return (at(i,j)*(1-tx) + at(i+1,j)*tx)*(1-ty) + (at(i,j+1)*(1-tx) + at(i+1,j+1)*tx)*ty
    }
    info[7] = info[24] + info[25]*sample(canyonSamples, n, n, info[20], info[21])
            + info[12] + info[13]*sample(reliefSamples, w, h, info[8], info[9])
    func upload(_ format: MTLPixelFormat, _ width: Int, _ height: Int, _ bytes: UnsafeRawPointer, _ rowBytes: Int, mipmapped: Bool) throws -> MTLTexture {
      let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: width, height: height, mipmapped: mipmapped)
      desc.usage = [.shaderRead, .renderTarget]
      desc.storageMode = .private
      let staging = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: width, height: height, mipmapped: false)
      staging.storageMode = .shared
      guard let texture = device.makeTexture(descriptor: desc), let upload = device.makeTexture(descriptor: staging),
            let queue = device.makeCommandQueue(), let command = queue.makeCommandBuffer(),
            let blit = command.makeBlitCommandEncoder() else { throw CocoaError(.coderInvalidValue) }
      upload.replace(region: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0, withBytes: bytes, bytesPerRow: rowBytes)
      blit.copy(from: upload, sourceSlice: 0, sourceLevel: 0, to: texture, destinationSlice: 0, destinationLevel: 0,
                sliceCount: 1, levelCount: 1)
      if mipmapped { blit.generateMipmaps(for: texture) }
      blit.endEncoding()
      command.commit()
      command.waitUntilCompleted()
      return texture
    }
    relief = try reliefSamples.withUnsafeBytes { try upload(.r16Unorm, w, h, $0.baseAddress!, w*2, mipmapped: true) }
    canyon = try canyonSamples.withUnsafeBytes { try upload(.r16Unorm, n, n, $0.baseAddress!, n*2, mipmapped: true) }
    survey = try maskSamples.withUnsafeBytes { try upload(.r8Unorm, mw, mh, $0.baseAddress!, mw, mipmapped: false) }
    var zero: UInt16 = 0
    unlit = try upload(.r16Float, 1, 1, &zero, 2, mipmapped: false)
    // One shared heightfield for terrain, sunlight and wind emitters. The
    // static lighting is integrated once, including distant cast shadows.
    func basinTexture(_ format: MTLPixelFormat) throws -> MTLTexture {
      let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: 2048, height: 2048, mipmapped: true)
      desc.storageMode = .private
      desc.usage = [.shaderRead, .shaderWrite]
      guard let texture = device.makeTexture(descriptor: desc) else { throw CocoaError(.coderInvalidValue) }
      return texture
    }
    basin = try basinTexture(.rg16Float)
    basinLight = try basinTexture(.rgba8Unorm)
    guard let bakeQueue = device.makeCommandQueue(), let bake = bakeQueue.makeCommandBuffer() else {
      throw CocoaError(.coderInvalidValue)
    }
    func mapBasin(_ library: MTLLibrary, _ info: [Float], _ name: String, _ textures: [MTLTexture]) throws {
      guard let function = library.makeFunction(name: name) else { throw CocoaError(.fileReadCorruptFile) }
      let pipeline = try device.makeComputePipelineState(function: function)
      guard let encoder = bake.makeComputeCommandEncoder() else { throw CocoaError(.coderInvalidValue) }
      encoder.setComputePipelineState(pipeline)
      for (i, texture) in textures.enumerated() { encoder.setTexture(texture, index: i) }
      info.withUnsafeBytes { encoder.setBytes($0.baseAddress!, length: $0.count, index: 0) }
      let size = MTLSize(width: textures[0].width, height: textures[0].height, depth: 1)
      encoder.dispatchThreads(size, threadsPerThreadgroup: MTLSize(width: 16, height: 16, depth: 1))
      encoder.endEncoding()
    }
    try mapBasin(library, info, "shapeBasin", [basin, relief])
    try mapBasin(library, info, "lightBasin", [basin, basinLight])
    guard let mips = bake.makeBlitCommandEncoder() else { throw CocoaError(.coderInvalidValue) }
    mips.generateMipmaps(for: basin)
    mips.generateMipmaps(for: basinLight)
    mips.endEncoding()
    bake.commit()
    bake.waitUntilCompleted()
    if let error = bake.error { throw error }
    // The basin textures resolve metre-scale relief independently of the fan.
    info[32] = min(info[32], 700)
    info[33] = min(info[33], 520)
    // Two triangles per cell of the ring-and-spoke fan; vertex ids index the fan.
    let rings = Int(info[32]), spokes = Int(info[33])
    guard rings > 1, spokes > 1 else { throw CocoaError(.fileReadCorruptFile) }
    var fan = [UInt32]()
    fan.reserveCapacity(rings * spokes * 6)
    let row = UInt32(spokes + 1)
    for r in 0..<UInt32(rings) { for k in 0..<UInt32(spokes) {
      let a = r*row + k
      fan += [a, a+row, a+1, a+1, a+row, a+row+1]
    } }
    guard let buffer = device.makeBuffer(bytes: fan, length: fan.count * 4, options: .storageModeShared) else {
      throw CocoaError(.coderInvalidValue)
    }
    indices = buffer
    room = try Self.pipeline(device, library, "roomVertex", "roomLight")
    landscape = try Self.pipeline(device, library, "terrainVertex", "terrainLight")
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

    func projectionDepth(_ width: Int) throws -> MTLTexture {
      let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .depth32Float, width: width, height: 1000, mipmapped: false)
      desc.usage = [.renderTarget, .shaderRead]
      desc.storageMode = .private
      guard let map = device.makeTexture(descriptor: desc) else { throw CocoaError(.coderInvalidValue) }
      return map
    }
    studyDepth = try projectionDepth(1600)
    wideDepth = try projectionDepth(1900)
    let studyPipeline = MTLRenderPipelineDescriptor()
    studyPipeline.vertexFunction = library.makeFunction(name: "terrainVertex")
    studyPipeline.depthAttachmentPixelFormat = .depth32Float
    let depthOnly = try device.makeRenderPipelineState(descriptor: studyPipeline)
    guard let command = bakeQueue.makeCommandBuffer() else { throw CocoaError(.coderInvalidValue) }
    let close = FlightFrame(viewport: SIMD4(1600, 1000, 0, 0), projection: 1)
    let wide = FlightFrame(viewport: SIMD4(1900, 1000, 0, 0), projection: 2)
    for (target, frame) in [(studyDepth, close), (wideDepth, wide)] {
      let pass = MTLRenderPassDescriptor()
      pass.depthAttachment.texture = target
      pass.depthAttachment.clearDepth = 1
      pass.depthAttachment.loadAction = .clear
      pass.depthAttachment.storeAction = .store
      guard let encoder = command.makeRenderCommandEncoder(descriptor: pass) else { throw CocoaError(.coderInvalidValue) }
      var reference = frame
      encoder.setRenderPipelineState(depthOnly)
      encoder.setDepthStencilState(depth)
      encoder.setVertexBytes(&reference, length: MemoryLayout<FlightFrame>.stride, index: 2)
      bindTerrain(encoder)
      encoder.drawIndexedPrimitives(type: .triangle, indexCount: indices.length / 4, indexType: .uint32,
                                    indexBuffer: indices, indexBufferOffset: 0)
      encoder.endEncoding()
    }
    command.commit()
    command.waitUntilCompleted()
    if let error = command.error { throw error }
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

  func bindInfo(_ encoder: MTLRenderCommandEncoder) {
    info.withUnsafeBytes { raw in
      encoder.setFragmentBytes(raw.baseAddress!, length: raw.count, index: 1)
      encoder.setVertexBytes(raw.baseAddress!, length: raw.count, index: 3)
    }
  }

  func bindGrainGround(_ encoder: MTLComputeCommandEncoder) {
    info.withUnsafeBytes { encoder.setBytes($0.baseAddress!, length: $0.count, index: 6) }
    encoder.setTexture(basin, index: 4)
    encoder.setTexture(relief, index: 5)
    encoder.setTexture(canyon, index: 6)
    encoder.setTexture(survey, index: 7)
  }

  private func bindTerrain(_ encoder: MTLRenderCommandEncoder) {
    info.withUnsafeBytes { encoder.setVertexBytes($0.baseAddress!, length: $0.count, index: 3) }
    encoder.setVertexTexture(relief, index: 2)
    encoder.setVertexTexture(canyon, index: 3)
    encoder.setVertexTexture(survey, index: 4)
    encoder.setVertexTexture(basin, index: 5)
  }

  func begin(_ command: MTLCommandBuffer, pass: MTLRenderPassDescriptor, frame: FlightFrame, shadow: MTLTexture?) -> MTLRenderCommandEncoder? {
    var f = frame
    guard let encoder = command.makeRenderCommandEncoder(descriptor: pass) else { return nil }
    info.withUnsafeBytes { encoder.setFragmentBytes($0.baseAddress!, length: $0.count, index: 1) }
    encoder.setRenderPipelineState(room)
    encoder.setFragmentBytes(&f, length: MemoryLayout<FlightFrame>.stride, index: 0)
    encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    encoder.setDepthStencilState(depth)
    encoder.setRenderPipelineState(landscape)
    encoder.setVertexBytes(&f, length: MemoryLayout<FlightFrame>.stride, index: 2)
    bindTerrain(encoder)
    encoder.setFragmentTexture(detail, index: 0)
    encoder.setFragmentTexture(overview, index: 1)
    encoder.setFragmentTexture(canyonColour, index: 2)
    encoder.setFragmentTexture(survey, index: 3)
    encoder.setFragmentTexture(shadow ?? unlit, index: 4)
    encoder.setFragmentTexture(basin, index: 5)
    encoder.setFragmentTexture(basinLight, index: 6)
    encoder.setFragmentTexture(study, index: 7)
    encoder.setFragmentTexture(studyDepth, index: 8)
    encoder.setFragmentTexture(wideStudy, index: 9)
    encoder.setFragmentTexture(wideDepth, index: 10)
    encoder.drawIndexedPrimitives(type: .triangle, indexCount: indices.length / 4, indexType: .uint32,
                                  indexBuffer: indices, indexBufferOffset: 0)
    return encoder
  }

  func drawDust(_ encoder: MTLRenderCommandEncoder, frame: FlightFrame) {
    var f = frame
    encoder.setDepthStencilState(readOnlyDepth)
    encoder.setVertexBytes(&f, length: MemoryLayout<FlightFrame>.stride, index: 2)
    encoder.setRenderPipelineState(spindrift)
    encoder.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4, instanceCount: frame.viewport.w < 2.9 ? 1540 : 1300)
    encoder.setVertexTexture(basinLight, index: 6)
    encoder.setRenderPipelineState(dust)
    encoder.drawPrimitives(type: .point, vertexStart: 0, vertexCount: 6000)
  }
}
