// The engine of the real Safari as a program that other scripts can steer. No window is ever shown, and the keyboard and the mouse of
// the person at the Mac are never touched: the web view lies in a window that stays closed and only believes that it is open.
//
//   swiftc -O proof/safari.swift -o lab/safari     (or: swift proof/safari.swift)
//
// It reads one JSON command in each line and answers each with one line, {"id": the same, "value": ...} or {"id": ..., "error": "..."}:
//   {"id":1,"do":"open","url":"file:///...","w":1440,"h":900,"dark":false,"early":false}   loads a page. From the disk it may read the
//                                                   folder of the page. early: it answers as soon as something of the page is there
//   {"id":2,"do":"js","code":"document.title"}      the value of an expression; a promise is waited for
//   {"id":3,"do":"click","x":10,"y":20}  "move"     a real click (down and up) or a move of the mouse, seen from the top left
//   {"id":4,"do":"type","text":"abc"}               into the field that is chosen, sign by sign, taking the place of what is selected
//   {"id":5,"do":"key","key":"ArrowUp","shift":false}
//   {"id":6,"do":"shot","file":"/x.png"}            a picture of what one would see
//   {"id":7,"do":"seen"}                            errors of the page since it was opened
//   {"id":8,"do":"saved","folder":"/x"}             from now on, what the page saves goes into this folder
import AppKit
import WebKit

final class Closed: NSWindow {
  override var isVisible: Bool { true }
  override var isKeyWindow: Bool { true }
  override var isMainWindow: Bool { true }
  override var canBecomeKey: Bool { true }
  override var isOnActiveSpace: Bool { true }
  override var occlusionState: NSWindow.OcclusionState { .visible }
}

let watch = """
window.__seen=[];addEventListener('error',e=>__seen.push('error: '+(e.message||'did not load: '+(e.target&&(e.target.outerHTML||'').slice(0,200))+' in '+location.href)),true);addEventListener('unhandledrejection',e=>__seen.push('rejected: '+(e.reason&&e.reason.message||e.reason)));
addEventListener('securitypolicyviolation',e=>__seen.push('against the rule of the page: '+e.violatedDirective+' '+e.blockedURI));
{const old=console.error;console.error=(...a)=>{__seen.push('console: '+a.join(' '));old.apply(console,a)}}
"""

final class Driver: NSObject, WKNavigationDelegate, WKDownloadDelegate {
  let window: Closed, view: WKWebView
  var opened: ((String?) -> Void)?, folder = NSTemporaryDirectory(), number = 0, mouse = NSPoint.zero, early = false

  override init() {
    let c = WKWebViewConfiguration()
    c.websiteDataStore = .nonPersistent()
    c.userContentController.addUserScript(WKUserScript(source: watch, injectionTime: .atDocumentStart, forMainFrameOnly: true))
    let r = NSRect(x: 0, y: 0, width: 1440, height: 900)
    view = WKWebView(frame: r, configuration: c)
    window = Closed(contentRect: r, styleMask: [.borderless], backing: .buffered, defer: true)
    super.init()
    window.contentView = view
    window.acceptsMouseMovedEvents = true
    view.navigationDelegate = self
    window.makeFirstResponder(view)
  }
  func loaded(_ e: String?) { let f = opened; opened = nil; f?(e) }
  func webView(_ v: WKWebView, didCommit n: WKNavigation!) { if early && v.url?.absoluteString != "about:blank" { loaded(nil) } }
  func webView(_ v: WKWebView, didFinish n: WKNavigation!) { loaded(nil) }
  func webView(_ v: WKWebView, didFail n: WKNavigation!, withError e: Error) { loaded(e.localizedDescription) }
  func webView(_ v: WKWebView, didFailProvisionalNavigation n: WKNavigation!, withError e: Error) { loaded(e.localizedDescription) }
  func webView(_ v: WKWebView, decidePolicyFor a: WKNavigationAction, decisionHandler d: @escaping (WKNavigationActionPolicy) -> Void) {
    d(a.shouldPerformDownload ? .download : .allow)
  }
  func webView(_ v: WKWebView, navigationAction a: WKNavigationAction, didBecome x: WKDownload) { x.delegate = self }
  func download(_ x: WKDownload, decideDestinationUsing r: URLResponse, suggestedFilename n: String, completionHandler d: @escaping (URL?) -> Void) {
    d(URL(fileURLWithPath: folder).appendingPathComponent(n))
  }

  func event(_ t: NSEvent.EventType, _ clicks: Int) -> NSEvent {
    number += 1
    return NSEvent.mouseEvent(with: t, location: mouse, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
      windowNumber: window.windowNumber, context: nil, eventNumber: number, clickCount: clicks, pressure: t == .leftMouseDown ? 1 : 0)!
  }
  /// WebKit hears of moves through the areas that it watches, not through the view itself.
  func moved() {
    let e = event(.mouseMoved, 0)
    var told = false
    for a in view.trackingAreas {
      if let o = a.owner as? NSResponder, o !== view { o.mouseMoved(with: e); told = true }
      else if let o = a.owner as? NSObject, o !== view, o.responds(to: #selector(NSResponder.mouseMoved(with:))) { o.perform(#selector(NSResponder.mouseMoved(with:)), with: e); told = true }
    }
    if !told { view.mouseMoved(with: e) }
  }
  func press(_ chars: String, _ code: UInt16, _ shift: Bool) {
    for t in [NSEvent.EventType.keyDown, .keyUp] {
      let e = NSEvent.keyEvent(with: t, location: .zero, modifierFlags: shift ? .shift : [], timestamp: ProcessInfo.processInfo.systemUptime,
        windowNumber: window.windowNumber, context: nil, characters: chars, charactersIgnoringModifiers: chars, isARepeat: false, keyCode: code)!
      if t == .keyDown { view.keyDown(with: e) } else { view.keyUp(with: e) }
    }
  }
  static let keys: [String: (Int, UInt16)] = [
    "ArrowUp": (NSUpArrowFunctionKey, 126), "ArrowDown": (NSDownArrowFunctionKey, 125), "ArrowLeft": (NSLeftArrowFunctionKey, 123),
    "ArrowRight": (NSRightArrowFunctionKey, 124), "PageUp": (NSPageUpFunctionKey, 116), "PageDown": (NSPageDownFunctionKey, 121),
    "Home": (NSHomeFunctionKey, 115), "End": (NSEndFunctionKey, 119), "Tab": (9, 48), "Enter": (13, 36), "Escape": (27, 53), "Backspace": (127, 51),
  ]

  func run(_ c: [String: Any], _ done: @escaping (Any?, String?) -> Void) {
    let number = { (k: String, d: Double) in (c[k] as? NSNumber)?.doubleValue ?? d }
    let soon = { (t: Double) in DispatchQueue.main.asyncAfter(deadline: .now() + t) { done(nil, nil) } }
    switch c["do"] as? String ?? "" {
    case "open":
      guard let s = c["url"] as? String, let url = URL(string: s) else { return done(nil, "no address") }
      view.appearance = NSAppearance(named: c["dark"] as? Bool == true ? .darkAqua : .aqua)
      let size = NSSize(width: number("w", 1440), height: number("h", 900))
      window.setContentSize(size)
      view.frame = NSRect(origin: .zero, size: size)
      // First an empty page, so that a page with another word behind the # is loaded anew.
      early = false
      opened = { _ in
        self.early = c["early"] as? Bool == true
        self.opened = { done(nil, $0) }
        if url.isFileURL { self.view.loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent()) } else { self.view.load(URLRequest(url: url)) }
      }
      view.loadHTMLString("<!DOCTYPE html>", baseURL: nil)
    case "js":
      view.callAsyncJavaScript("return await (\(c["code"] as? String ?? "null"))", arguments: [:], in: nil, in: .page) { r in
        switch r {
        case .success(let v): done(v, nil)
        case .failure(let e): done(nil, ((e as NSError).userInfo["WKJavaScriptExceptionMessage"] as? String) ?? e.localizedDescription)
        }
      }
    case "move", "click":
      mouse = NSPoint(x: number("x", 0), y: Double(view.frame.height) - number("y", 0))
      // A hand never comes in one jump: the engine takes the first event after a new page only as "the mouse is here".
      mouse.x -= 1
      moved()
      mouse.x += 1
      moved()
      if c["do"] as? String == "click" {
        view.mouseDown(with: event(.leftMouseDown, 1))
        view.mouseUp(with: event(.leftMouseUp, 1))
      }
      soon(0.03)
    case "type":
      let signs = Array(c["text"] as? String ?? "")
      func next(_ i: Int) {
        if i == signs.count { return soon(0.03) }
        view.insertText(String(signs[i]))
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.025) { next(i + 1) }
      }
      next(0)
    case "key":
      guard let k = Driver.keys[c["key"] as? String ?? ""] else { return done(nil, "no such key") }
      press(String(UnicodeScalar(UInt32(k.0))!), k.1, c["shift"] as? Bool == true)
      soon(0.04)
    case "shot":
      view.takeSnapshot(with: nil) { image, e in
        guard let t = image?.tiffRepresentation, let b = NSBitmapImageRep(data: t)?.representation(using: .png, properties: [:]) else {
          return done(nil, e?.localizedDescription ?? "no picture")
        }
        do { try b.write(to: URL(fileURLWithPath: c["file"] as? String ?? "")); done(nil, nil) } catch { done(nil, error.localizedDescription) }
      }
    case "seen": view.evaluateJavaScript("window.__seen||[]") { v, e in done(v, e?.localizedDescription) }
    case "saved": folder = c["folder"] as? String ?? folder; done(nil, nil)
    default: done(nil, "no such command")
    }
  }
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)  // no picture in the Dock, never in front
let driver = Driver()
func answer(_ id: Any, _ v: Any?, _ e: String?) {
  var o: [String: Any] = ["id": id]
  if let e = e { o["error"] = e } else { o["value"] = v ?? NSNull() }
  let d = (JSONSerialization.isValidJSONObject(o) ? try? JSONSerialization.data(withJSONObject: o) : nil) ?? Data("{\"id\":\(id),\"error\":\"no JSON\"}".utf8)
  FileHandle.standardOutput.write(d + Data("\n".utf8))
}
Thread.detachNewThread {
  while let line = readLine() {
    guard let c = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any] else { continue }
    DispatchQueue.main.async { driver.run(c) { answer(c["id"] ?? 0, $0, $1) } }
  }
  exit(0)
}
app.run()
