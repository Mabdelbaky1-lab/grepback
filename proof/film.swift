// swift proof/film.swift FOLDER OUT.mp4 : makes a film of the pictures that proof/film.mjs left in FOLDER (en or ar), with
// their real times. For places that take no GIF. It needs only what a Mac has, shows no window and has no sound.
import AVFoundation
import AppKit

struct Times: Decodable {
    let pictures: [Picture]
    let end: Double
    struct Picture: Decodable {
        let name: String
        let at: Double
        init(from d: Decoder) throws {
            var l = try d.unkeyedContainer()
            name = try l.decode(String.self)
            at = try l.decode(Double.self)
        }
    }
}
let from = URL(fileURLWithPath: CommandLine.arguments[1]), to = URL(fileURLWithPath: CommandLine.arguments[2])
let times = try JSONDecoder().decode(Times.self, from: Data(contentsOf: from.appendingPathComponent("times.json")))
func picture(_ name: String) -> CGImage {
    let source = CGImageSourceCreateWithURL(from.appendingPathComponent(name) as CFURL, nil)!
    return CGImageSourceCreateImageAtIndex(source, 0, nil)!
}
let first = picture(times.pictures[0].name)
let (w, h) = (first.width, first.height)
try? FileManager.default.removeItem(at: to)
let film = try AVAssetWriter(outputURL: to, fileType: .mp4)
film.shouldOptimizeForNetworkUse = true
let track = AVAssetWriterInput(mediaType: .video, outputSettings: [
    AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: w, AVVideoHeightKey: h,
    AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 900_000, AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel],
])
track.expectsMediaDataInRealTime = false
let input = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: track, sourcePixelBufferAttributes: [
    kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
    kCVPixelBufferWidthKey as String: w, kCVPixelBufferHeightKey as String: h,
])
film.add(track)
guard film.startWriting() else { fatalError("\(String(describing: film.error))") }
film.startSession(atSourceTime: .zero)
// 30 pictures in a second: each one shows what stood on the screen at that moment.
var at = -1
var buffer: CVPixelBuffer!
for n in 0..<Int(times.end * 30) {
    var k = max(at, 0)
    while k + 1 < times.pictures.count && times.pictures[k + 1].at <= Double(n) / 30 { k += 1 }
    if k != at {
        at = k
        CVPixelBufferPoolCreatePixelBuffer(nil, input.pixelBufferPool!, &buffer)
        CVPixelBufferLockBaseAddress(buffer, [])
        let c = CGContext(data: CVPixelBufferGetBaseAddress(buffer), width: w, height: h, bitsPerComponent: 8,
                          bytesPerRow: CVPixelBufferGetBytesPerRow(buffer), space: CGColorSpace(name: CGColorSpace.sRGB)!,
                          bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
        c.draw(picture(times.pictures[k].name), in: CGRect(x: 0, y: 0, width: w, height: h))
        CVPixelBufferUnlockBaseAddress(buffer, [])
    }
    while !track.isReadyForMoreMediaData { usleep(2000) }
    if !input.append(buffer, withPresentationTime: CMTime(value: Int64(n), timescale: 30)) { fatalError("\(String(describing: film.error))") }
}
track.markAsFinished()
let done = DispatchSemaphore(value: 0)
film.finishWriting { done.signal() }
done.wait()
print(film.status == .completed ? "\(to.path): \(try Data(contentsOf: to).count / 1000) KB" : "failed: \(String(describing: film.error))")
exit(film.status == .completed ? 0 : 1)
