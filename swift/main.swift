import Carbon
import ServiceManagement
import SwiftUI

let fm = FileManager.default
let ws = NSWorkspace.shared
let dir = fm.homeDirectoryForCurrentUser.appendingPathComponent(
  "Library/Application Support/Wisp Swift")
func save<T: Encodable>(_ data: T, _ file: String) {
  let enc = JSONEncoder()
  enc.outputFormatting = [.prettyPrinted, .sortedKeys]
  try? enc.encode(data).write(to: dir.appendingPathComponent(file), options: .atomic)
}
func read<T: Decodable>(_ file: String, _ fallback: T) -> T {
  guard let data = try? Data(contentsOf: dir.appendingPathComponent(file)),
    let x = try? JSONDecoder().decode(T.self, from: data)
  else { return fallback }
  return x
}
func attr(_ w: AXUIElement, _ key: String) -> CFTypeRef? {
  var v: CFTypeRef?
  AXUIElementCopyAttributeValue(w, key as CFString, &v)
  return v
}
struct Row {
  var name: String, kind: String, path: String = ""
  var detail: String = ""
  var win: AXUIElement? = nil
  var pid: pid_t = 0
  var id: String { kind + (kind == "App" ? path : name) + String(pid) }
}
final class Model: ObservableObject {
  @Published var rows = [Row]()
  @Published var index = 0
  var click: (Int) -> Void = { _ in }
}
struct Results: View {
  @ObservedObject var model: Model
  var body: some View {
    VStack(spacing: 0) {
      ForEach(Array(model.rows.enumerated()), id: \.offset) { i, r in
        HStack(spacing: 11) {
          if !r.path.isEmpty {
            Image(nsImage: ws.icon(forFile: r.path)).resizable().frame(width: 22, height: 22)
          } else {
            Image(systemName: r.kind == "Copy" ? "equal" : "chevron.right").frame(width: 22)
          }
          Text(r.name).lineLimit(1).truncationMode(.middle)
          Spacer()
          if model.index == i {
            Text((r.detail.isEmpty ? r.kind : r.detail) + "  ↵").foregroundStyle(.secondary).font(
              .system(size: 12))
          }
        }.font(.system(size: 14)).padding(.horizontal, 12).frame(height: 40).background(
          RoundedRectangle(cornerRadius: 10).fill(Color.primary.opacity(model.index == i ? 0.1 : 0))
        ).contentShape(Rectangle()).onTapGesture { model.click(i) }
      }
    }
  }
}
final class Panel: NSPanel { override var canBecomeKey: Bool { true } }
let commands = ["apps", "windows", "files", "clipboard", "calculator", "settings"]
let keys = "asdfhgzxcv_bqweryt123465=97-80]ou[ip_lj'k;\\,/nm."
func register(_ spec: String, _ i: Int) -> EventHotKeyRef? {
  let a = spec.lowercased().components(separatedBy: "+")
  let mods = a.dropLast().reduce(0) {
    $0 | (["ctrl": controlKey, "option": optionKey, "cmd": cmdKey, "shift": shiftKey][$1] ?? 0)
  }
  let codes = ["space": 49, "tab": 48, "return": 36]
  guard let last = a.last,
    let code = codes[last] ?? Array(keys).firstIndex(where: { String($0) == last }), mods != 0
  else { return nil }
  var ref: EventHotKeyRef?
  RegisterEventHotKey(
    UInt32(code), UInt32(mods), EventHotKeyID(signature: 12345, id: UInt32(i)),
    GetApplicationEventTarget(), 0, &ref)
  return ref
}
final class Launcher: NSObject, NSApplicationDelegate, NSTextFieldDelegate, NSWindowDelegate {
  let panel = Panel(
    contentRect: NSRect(x: 0, y: 0, width: 500, height: 60),
    styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
  let model = Model(), field = NSTextField(), glass = NSVisualEffectView()
  lazy var list = NSHostingView(rootView: Results(model: model))
  var prefs = Settings(), rank = Rank(), apps = [Row](), windows = [Row](), clips = [String](),
    rates = [String: Double]()
  var tap: CFMachPort?, tapSource: CFRunLoopSource?, cycling = false
  var hooks = [EventHotKeyRef](), offset = 0, change = 0, results = [Row](), files = [Row](),
    lastQuery = "", position = 0
  var task: DispatchWorkItem?
  var menu = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
  var smoke = CommandLine.arguments.contains("--smoke")
  // Mirror the Rust resize sequence without reserving shortcuts or changing settings.
  func profilePanel(_ step: Int) {
    FileHandle.standardError.write(Data("step \(step) height \(panel.frame.height) count \(results.count)\n".utf8))
    if step > 0 { precondition(panel.frame.height == [0, 60, 100, 340, 60][step]) }
    switch step {
    case 0: show("")
    case 4:
      hide()
      FileHandle.standardError.write(Data("WISP HIDDEN\n".utf8))
      return
    default:
      if step == 2 { precondition(model.rows.first?.name.hasPrefix("93.42") == true) }
      field.stringValue = ["", "100 usd to eur", "apps ", ""][step]
      NotificationCenter.default.post(name: NSControl.textDidChangeNotification, object: field)
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { self.profilePanel(step + 1) }
  }
  func applicationDidFinishLaunching(_ note: Notification) {
    let profile = CommandLine.arguments.contains("--profile")
    let test = profile || CommandLine.arguments.contains("--ui-test")
    if !smoke && !test {
      try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
      prefs = read("settings.json", Settings())
      rank = read("rank.json", Rank())
      if !fm.fileExists(atPath: dir.appendingPathComponent("settings.json").path) {
        save(prefs, "settings.json")
      }
    }
    panel.level = .popUpMenu
    panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
    panel.backgroundColor = .clear
    panel.isOpaque = false
    panel.hasShadow = true
    panel.hidesOnDeactivate = false
    panel.delegate = self
    glass.material = .underWindowBackground
    glass.state = .active
    glass.blendingMode = .behindWindow
    glass.wantsLayer = true
    glass.layer?.cornerRadius = 19
    glass.layer?.masksToBounds = true
    panel.contentView = glass
    field.isBordered = false
    field.drawsBackground = false
    field.font = .systemFont(ofSize: 22)
    field.placeholderString = "Search"
    field.focusRingType = .none
    field.delegate = self
    glass.addSubview(field)
    glass.addSubview(list)
    model.click = { [weak self] i in self?.choose(i, 0) }
    scan()
    if profile {
      prefs.disabled.append("files")
      rates = ["eur": 1, "usd": 1.0704]
      FileHandle.standardError.write(Data("WISP READY\n".utf8))
      DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self.profilePanel(0) }
      return
    }
    if test {
      guard let ref = register(Settings().shortcut, 0) else {
        fatalError("Default shortcut conflict")
      }
      UnregisterEventHotKey(ref)
      show("2+2")
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
        precondition(
          self.panel.isVisible && self.model.rows.first?.name == "4"
            && self.panel.frame.height == 100)
        precondition(self.field.currentEditor() != nil)
        self.field.stringValue = "apps saf"
        NotificationCenter.default.post(
          name: NSControl.textDidChangeNotification, object: self.field)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
          precondition(self.model.rows.contains { $0.name == "Safari" })
          self.hide()
          precondition(!self.panel.isVisible)
          print("Swift UI passed")
          exit(0)
        }
      }
      return
    }
    if smoke {
      render("s")
      print("Swift smoke", apps.count, results.count)
      exit(results.isEmpty ? 1 : 0)
    }
    menu.button?.title = "Wˢ"
    let m = NSMenu()
    for (i, s) in [
      "Show Wisp", "Settings", "Edit configuration", "Reload configuration", "Export settings",
      "Import settings", "Clear clipboard history", "Quit Wisp Swift",
    ].enumerated() {
      let item = m.addItem(withTitle: s, action: #selector(action(_:)), keyEquivalent: "")
      item.target = self
      item.tag = i
    }
    menu.menu = m
    var type = EventTypeSpec(
      eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
    InstallEventHandler(
      GetApplicationEventTarget(),
      { _, event, _ in
        var id = EventHotKeyID()
        GetEventParameter(
          event, UInt32(kEventParamDirectObject), UInt32(typeEventHotKeyID), nil,
          MemoryLayout<EventHotKeyID>.size, nil, &id)
        launcher.hot(Int(id.id))
        return noErr
      }, 1, &type, nil, nil)
    apply()
    if let path = ws.frontmostApplication?.bundleURL?.path { track(path) }
    ws.notificationCenter.addObserver(
      forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main
    ) { note in
      if let a = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication,
        a.activationPolicy == .regular, let path = a.bundleURL?.path
      {
        launcher.track(path)
      }
    }
    NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] e in
      guard let self, self.panel.isKeyWindow else { return e }
      let cmd = e.modifierFlags.contains(.command)
      let opt = e.modifierFlags.contains(.option)
      switch e.keyCode {
      case 53: self.hide()
      case 125, 126: self.move(e.keyCode == 125 ? 1 : -1)
      case 36, 76: self.choose(self.model.index, cmd ? 1 : 0)
      case 12 where cmd: self.choose(self.model.index, opt ? 3 : 2)
      case 46 where cmd: self.choose(self.model.index, 4)
      case 13 where cmd: self.choose(self.model.index, 5)
      case 43 where cmd: self.show("settings ")
      case 0, 7, 8, 9:
        guard cmd else { return e }
        let sel = [0: "selectAll:", 7: "cut:", 8: "copy:", 9: "paste:"][Int(e.keyCode)]!
        NSApp.sendAction(NSSelectorFromString(sel), to: nil, from: nil)
      default: return e
      }
      return nil
    }
    change = NSPasteboard.general.changeCount
    Timer.scheduledTimer(withTimeInterval: 0.65, repeats: true) { _ in launcher.clip() }
    rates = read("rates.json", [:])
    if prefs.enabled("calculator") {
      URLSession.shared.dataTask(
        with: URL(string: "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml")!
      ) { data, _, _ in
        if let data {
          let r = parseRates(String(decoding: data, as: UTF8.self))
          if r.count > 1 {
            DispatchQueue.main.async {
              launcher.rates = r
              save(r, "rates.json")
            }
          }
        }
      }.resume()
    }
  }
  func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool
  {
    show("")
    return true
  }
  func installSwitcher() -> Bool {
    if let tapSource { CFRunLoopRemoveSource(CFRunLoopGetMain(), tapSource, .commonModes) }
    if let tap { CFMachPortInvalidate(tap) }
    tap = nil
    tapSource = nil
    cycling = false
    guard prefs.commandTab && prefs.enabled("windows") else { return true }
    guard AXIsProcessTrusted() else { return false }
    let mask =
      (1 << CGEventType.keyDown.rawValue) | (1 << CGEventType.flagsChanged.rawValue) as CGEventMask
    tap = CGEvent.tapCreate(
      tap: .cgSessionEventTap, place: .headInsertEventTap, options: .defaultTap,
      eventsOfInterest: mask,
      callback: { _, type, event, _ in
        let flags = event.flags
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
          if let t = launcher.tap { CGEvent.tapEnable(tap: t, enable: true) }
        }
        if type == .keyDown && event.getIntegerValueField(.keyboardEventKeycode) == 48
          && flags.contains(.maskCommand) && !flags.contains(.maskControl)
          && !flags.contains(.maskAlternate)
        {
          let backwards = flags.contains(.maskShift)
          DispatchQueue.main.async {
            if !launcher.cycling {
              launcher.show("windows ")
              launcher.gather()
              launcher.render("windows ")
              launcher.cycling = true
              if backwards { launcher.move(-1) }
            } else {
              launcher.move(backwards ? -1 : 1)
            }
          }
          return nil
        }
        if type == .flagsChanged && !flags.contains(.maskCommand) {
          DispatchQueue.main.async {
            if launcher.cycling {
              launcher.cycling = false
              if launcher.panel.isVisible && launcher.results.first?.kind == "Window" {
                launcher.choose(launcher.model.index, 0)
              } else {
                launcher.hide()
              }
            }
          }
        }
        return Unmanaged.passUnretained(event)
      }, userInfo: nil)
    guard let tap else { return false }
    tapSource = CFMachPortCreateRunLoopSource(nil, tap, 0)
    CFRunLoopAddSource(CFRunLoopGetMain(), tapSource, .commonModes)
    CGEvent.tapEnable(tap: tap, enable: true)
    return true
  }
  func apply() {
    hooks.forEach { UnregisterEventHotKey($0) }
    hooks = []
    let specs =
      [prefs.shortcut] + commands.map { prefs.enabled($0) ? (prefs.shortcuts[$0] ?? "") : "" }
    var failures = [String]()
    if !installSwitcher() {
      failures.append("⌘ Tab needs Accessibility. Reload configuration after enabling.")
    }
    for (i, x) in specs.enumerated() where !x.isEmpty {
      if let h = register(x, i) { hooks.append(h) } else { failures.append(x) }
    }
    menu.button?.title = failures.isEmpty ? "Wˢ" : "Wˢ !"
    menu.button?.toolTip = "Unavailable: " + failures.joined(separator: ", ")
    if !prefs.enabled("files") {
      files = []
      task?.cancel()
    }
    if !prefs.history || !prefs.enabled("clipboard") {
      clips = []
      change = NSPasteboard.general.changeCount
    }
    panel.appearance = NSAppearance(named: prefs.appearance == "light" ? .aqua : .darkAqua)
    glass.layer?.backgroundColor =
      (prefs.appearance == "light" ? NSColor.white : NSColor.black).withAlphaComponent(
        min(1, max(0, prefs.tint))
      ).cgColor
  }
  @objc func action(_ sender: NSMenuItem) {
    switch sender.tag {
    case 0: show("")
    case 1: show("settings ")
    case 2: ws.open(dir.appendingPathComponent("settings.json"))
    case 3: load(dir.appendingPathComponent("settings.json"))
    case 4:
      let p = NSSavePanel()
      p.nameFieldStringValue = "Wisp.json"
      if p.runModal() == .OK, let u = p.url {
        try? Data(contentsOf: dir.appendingPathComponent("settings.json")).write(to: u)
      }
    case 5:
      let p = NSOpenPanel()
      if p.runModal() == .OK, let u = p.url { load(u) }
    case 6: clips = []
    default: NSApp.terminate(nil)
    }
  }
  func load(_ u: URL) {
    do {
      let p = try JSONDecoder().decode(Settings.self, from: Data(contentsOf: u))
      prefs = p
      save(p, "settings.json")
      apply()
    } catch { NSAlert(error: error).runModal() }
  }
  func clip() {
    guard prefs.history, prefs.enabled("clipboard") else { return }
    let p = NSPasteboard.general
    if p.changeCount == change { return }
    change = p.changeCount
    guard
      !(p.types ?? []).contains(where: {
        $0.rawValue.contains("Concealed") || $0.rawValue.contains("Transient")
      }), let s = p.string(forType: .string), !s.isEmpty, s.utf8.count < 65536
    else { return }
    clips.removeAll { $0 == s }
    clips.insert(s, at: 0)
    clips = Array(clips.prefix(50))
  }
  func scan() {
    var seen = Set<String>()
    apps = []
    func walk(_ root: String, _ depth: Int) {
      for name in (try? fm.contentsOfDirectory(atPath: root)) ?? [] where !name.hasPrefix(".") {
        let path = root + "/" + name
        if name.hasSuffix(".app") {
          if seen.insert(path).inserted {
            apps.append(Row(name: String(name.dropLast(4)), kind: "App", path: path))
          }
        } else if depth > 0 && !name.contains(".") {
          walk(path, depth - 1)
        }
      }
    }
    for root in [
      "/Applications", "/System/Applications",
      fm.homeDirectoryForCurrentUser.path + "/Applications", "/System/Library/CoreServices",
    ] { walk(root, root.contains("CoreServices") ? 0 : 2) }
    apps.sort { $0.name < $1.name }
  }
  func setting(_ k: String) -> Row {
    let states = [
      "Clipboard history": prefs.history, "Adaptive ranking": prefs.adaptive,
      "Launch at login": SMAppService.mainApp.status == .enabled, "Replace ⌘ Tab": prefs.commandTab,
      "Light appearance": prefs.appearance == "light",
    ]
    let value = k.hasPrefix("Enable ") ? prefs.enabled(String(k.dropFirst(7))) : states[k]
    return Row(name: k, kind: "Setting", detail: value.map { $0 ? "On" : "Off" } ?? "")
  }
  var activePaths = [String](), recentWindows = [AXUIElement]()
  func track(_ path: String) {
    activePaths.removeAll { $0 == path }
    activePaths.insert(path, at: 0)
    activePaths = Array(activePaths.prefix(64))
  }
  func gather() {
    windows = []
    let front = ws.frontmostApplication?.processIdentifier
    for a in ws.runningApplications where a.activationPolicy == .regular {
      guard let path = a.bundleURL?.path else { continue }
      if !apps.contains(where: { $0.path == path }) {
        apps.append(Row(name: a.localizedName ?? path, kind: "App", path: path))
      }
      guard prefs.enabled("windows"), AXIsProcessTrusted() else { continue }
      let ax = AXUIElementCreateApplication(a.processIdentifier)
      AXUIElementSetMessagingTimeout(ax, 0.06)
      if a.processIdentifier == front, let focus = attr(ax, "AXFocusedWindow") {
        let w = focus as! AXUIElement
        recentWindows.removeAll { CFEqual($0, w) }
        recentWindows.insert(w, at: 0)
        recentWindows = Array(recentWindows.prefix(64))
      }
      for w in attr(ax, "AXWindows") as? [AXUIElement] ?? [] {
        let title = attr(w, "AXTitle") as? String ?? ""
        windows.append(
          Row(
            name: title.isEmpty ? a.localizedName ?? path : title + " · " + (a.localizedName ?? ""),
            kind: "Window", path: path, win: w, pid: a.processIdentifier))
      }
    }
    windows.sort { ($0.pid == front ? 0 : 1) > ($1.pid == front ? 0 : 1) }
  }
  func hot(_ i: Int) {
    if i == 0 && panel.isVisible { hide() } else { show(i == 0 ? "" : commands[i - 1] + " ") }
  }
  func show(_ q: String) {
    field.stringValue = q
    files = []
    lastQuery = ""
    let frame =
      (NSScreen.screens.first { $0.frame.contains(NSEvent.mouseLocation) } ?? NSScreen.main!)
      .visibleFrame
    panel.setFrameTopLeftPoint(NSPoint(x: frame.midX - 250, y: frame.minY + frame.height * 0.68))
    render(q)
    panel.makeKeyAndOrderFront(nil)
    panel.makeFirstResponder(field)
    field.currentEditor()?.selectedRange = NSRange(location: q.utf16.count, length: 0)
    DispatchQueue.main.async {
      if self.panel.isVisible && !self.cycling {
        self.gather()
        self.render(self.field.stringValue)
      }
    }
  }
  func hide() {
    cycling = false
    panel.orderOut(nil)
    task?.cancel()
  }
  func windowDidResignKey(_ notification: Notification) { hide() }
  func controlTextDidChange(_ obj: Notification) { render(field.stringValue) }
  func move(_ step: Int) {
    if field.stringValue.isEmpty && results.isEmpty {
      show("apps ")
      return
    }
    guard !results.isEmpty else { return }
    position = (position + step + results.count) % results.count
    draw()
  }
  func draw() {
    offset = max(0, min(position - 5, results.count - 7))
    model.rows = Array(results.dropFirst(offset).prefix(7))
    model.index = position - offset
    let h = CGFloat(60 + 40 * model.rows.count)
    var f = panel.frame
    f.origin.y = f.maxY - h
    f.size.height = h
    panel.setFrame(f, display: true)
    field.frame = NSRect(x: 19, y: h - 45, width: 462, height: 30)
    list.frame = NSRect(x: 8, y: 8, width: 484, height: h - 60)
  }
  func render(_ input: String) {
    position = 0
    let mode = commands.first { input.hasPrefix($0 + " ") } ?? ""
    let q = String(input.dropFirst(mode.isEmpty ? 0 : mode.count + 1)).trimmingCharacters(
      in: .whitespaces)
    if input != lastQuery {
      files = []
      task?.cancel()
      lastQuery = input
      if mode == "files" || mode.isEmpty, prefs.enabled("files"), q.count >= 2, q.count < 128 {
        let t = DispatchWorkItem {
          let p = Process()
          let pipe = Pipe()
          p.executableURL = URL(fileURLWithPath: "/usr/bin/mdfind")
          p.arguments = ["-onlyin", fm.homeDirectoryForCurrentUser.path, "-name", q]
          p.standardOutput = pipe
          guard (try? p.run()) != nil else { return }
          let paths = String(
            decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self
          ).split(separator: "\n").prefix(30)
          DispatchQueue.main.async {
            if self.panel.isVisible && self.lastQuery == input {
              self.files = paths.map {
                Row(
                  name: URL(fileURLWithPath: String($0)).lastPathComponent, kind: "File",
                  path: String($0))
              }
              let pos = self.position
              self.render(input)
              self.position = min(pos, max(0, self.results.count - 1))
              self.draw()
            }
          }
        }
        task = t
        DispatchQueue.global().asyncAfter(deadline: .now() + 0.18, execute: t)
      }
    }
    var pool = [Row]()
    if mode == "settings" {
      pool =
        ([
          "Clipboard history", "Adaptive ranking", "Launch at login", "Replace ⌘ Tab",
          "Light appearance", "Edit configuration", "Allow Accessibility", "Reload configuration",
          "Export settings", "Import settings", "Clear clipboard history", "Quit Wisp Swift",
        ] + commands.dropLast().map { "Enable " + $0 }).map { setting($0) }
    } else if mode == "clipboard" && prefs.enabled("clipboard") {
      pool = clips.map { Row(name: $0, kind: "Copy") }
    } else if !input.isEmpty {
      if (mode.isEmpty || mode == "apps") && prefs.enabled("apps") { pool += apps }
      if (mode.isEmpty || mode == "windows") && prefs.enabled("windows") { pool += windows }
      if mode.isEmpty {
        pool += commands.filter { prefs.enabled($0) }.map {
          Row(name: $0.capitalized, kind: "Search")
        }
      }
    }
    results = pool.compactMap { r -> (Row, Int)? in
      guard let score = rank.score(r.name, r.id, q, prefs) else { return nil }
      return (r, score)
    }.sorted { $0.1 > $1.1 }.map { $0.0 }
    if q.isEmpty && ["apps", "windows"].contains(mode) {
      func priority(_ r: Row) -> Int {
        if let win = r.win, let i = recentWindows.firstIndex(where: { CFEqual($0, win) }) {
          return i == 0 ? 250 : i
        }
        guard let i = activePaths.firstIndex(of: r.path) else { return 200 }
        return i == 0 ? 201 : 65 + i
      }
      results.sort { priority($0) < priority($1) }
    }
    if mode == "windows" && prefs.enabled("windows") && !AXIsProcessTrusted() {
      results = [Row(name: "Allow Accessibility", kind: "Setting")]
    }
    if mode == "clipboard" && prefs.enabled("clipboard") && !prefs.history {
      results = [Row(name: "Clipboard history", kind: "Setting")]
    }
    if (mode.isEmpty || mode == "calculator") && prefs.enabled("calculator"),
      let value = calculate(q, rates)
    {
      results.insert(Row(name: value, kind: "Copy"), at: 0)
    }
    if prefs.enabled("files") { results += files }
    draw()
  }
  func choose(_ i: Int, _ op: Int) {
    guard results.indices.contains(i + offset) else { return }
    let r = results[i + offset]
    if op != 0 && !["Window", "File", "App"].contains(r.kind) { return }
    if r.kind == "Search" {
      show(r.name.lowercased() + " ")
      return
    }
    if r.kind == "Setting" {
      switch r.name {
      case "Reload configuration", "Export settings", "Import settings", "Clear clipboard history",
        "Quit Wisp Swift":
        let idx = [
          "Reload configuration", "Export settings", "Import settings", "Clear clipboard history",
          "Quit Wisp Swift",
        ].firstIndex(of: r.name)!
        hide()
        if let item = menu.menu?.item(at: idx + 3) { action(item) }
        return
      case "Clipboard history":
        change = NSPasteboard.general.changeCount
        prefs.history.toggle()
      case "Adaptive ranking": prefs.adaptive.toggle()
      case "Replace ⌘ Tab": prefs.commandTab.toggle()
      case "Light appearance": prefs.appearance = prefs.appearance == "dark" ? "light" : "dark"
      case "Launch at login":
        do {
          if SMAppService.mainApp.status == .enabled {
            try SMAppService.mainApp.unregister()
            prefs.launchAtLogin = false
          } else {
            try SMAppService.mainApp.register()
            prefs.launchAtLogin = true
          }
        } catch { NSAlert(error: error).runModal() }
      case "Edit configuration":
        hide()
        ws.open(dir.appendingPathComponent("settings.json"))
        return
      case "Allow Accessibility":
        hide()
        ws.open(
          URL(
            string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!
        )
        return
      default:
        let key = String(r.name.dropFirst(7))
        if prefs.enabled(key) {
          prefs.disabled.append(key)
        } else {
          prefs.disabled.removeAll { $0 == key }
        }
      }
      save(prefs, "settings.json")
      apply()
      render(field.stringValue)
      return
    }
    hide()
    if r.kind == "Copy" {
      let p = NSPasteboard.general
      p.clearContents()
      p.setString(r.name, forType: .string)
      return
    }
    let url = URL(fileURLWithPath: r.path)
    if op == 1 {
      ws.activateFileViewerSelecting([url])
      return
    }
    if op == 2 || op == 3 {
      for a in ws.runningApplications where a.bundleURL?.path == r.path {
        if op == 3 { a.forceTerminate() } else { a.terminate() }
      }
      return
    }
    if op >= 4 && r.win == nil { return }
    if op == 0, let w = r.win {
      recentWindows.removeAll { CFEqual($0, w) }
      recentWindows.insert(w, at: 0)
      recentWindows = Array(recentWindows.prefix(64))
    }
    if op == 0 && r.kind != "File" {
      let raw = field.stringValue
      let q =
        commands.first { raw.hasPrefix($0 + " ") }.map { String(raw.dropFirst($0.count + 1)) }
        ?? raw
      rank.record(r.id, q, learn: prefs.adaptive)
      if r.kind == "App" { save(rank, "rank.json") }
    }
    if let w = r.win {
      if op == 5 {
        if let b = attr(w, "AXCloseButton") {
          AXUIElementPerformAction(b as! AXUIElement, "AXPress" as CFString)
        }
        return
      }
      AXUIElementSetAttributeValue(
        w, "AXMinimized" as CFString, op == 4 ? kCFBooleanTrue : kCFBooleanFalse)
      if op == 0 {
        NSRunningApplication(processIdentifier: r.pid)?.activate()
        AXUIElementPerformAction(w, "AXRaise" as CFString)
      }
    } else {
      ws.open(url)
    }
  }
}
if CommandLine.arguments.count == 3 && CommandLine.arguments[1] == "--bench" {
  benchmark(CommandLine.arguments[2])
  exit(0)
}
let app = NSApplication.shared
let launcher = Launcher()
app.setActivationPolicy(.accessory)
app.delegate = launcher
app.run()
