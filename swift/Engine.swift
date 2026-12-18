import Foundation

struct Settings: Codable {
  var shortcut = "ctrl+option+s"
  var shortcuts = [
    "files": "", "windows": "", "clipboard": "", "settings": "", "calculator": "", "apps": "",
  ]
  var aliases = ["sf": "Safari"]
  var disabled: [String] = []
  var adaptive = true
  var history = false
  var commandTab = false
  var tint = 0.18
  var appearance = "dark"
  var launchAtLogin = false
  func enabled(_ name: String) -> Bool { !disabled.contains(name) }
}

struct Rank: Codable {
  var uses = [String: Int]()
  var learned = [String: String]()
  var recent = [String]()
  mutating func record(_ key: String, _ query: String, learn: Bool) {
    recent.removeAll { $0 == key }
    recent.insert(key, at: 0)
    recent = Array(recent.prefix(64))
    if learn {
      uses[key, default: 0] += 1
      if !query.isEmpty { learned[query.lowercased()] = key }
    }
  }
  func score(_ title: String, _ id: String, _ query: String, _ settings: Settings) -> Int? {
    let name = title.lowercased()
    let q = query.lowercased()
    let rec = 64 - (recent.firstIndex(of: id) ?? 64)
    if q.isEmpty { return rec }
    if settings.aliases[q]?.lowercased() == name { return 10000 }
    var pos = name.startIndex
    var cost = 0
    for c in q {
      guard let i = name[pos...].firstIndex(of: c) else { return nil }
      cost += name.distance(from: pos, to: i)
      pos = name.index(after: i)
    }
    let base = name == q ? 4000 : name.hasPrefix(q) ? 1600 : name.contains(q) ? 900 : 400
    let bonus =
      settings.adaptive ? (learned[q] == id ? 2500 : 0) + min(120, uses[id] ?? 0) * 2 + rec : 0
    return base + bonus - min(300, cost * 4 + name.count)
  }
}

struct Parser {
  var chars: [Character]
  var index = 0
  mutating func take(_ c: Character) -> Bool {
    if index < chars.count && chars[index] == c {
      index += 1
      return true
    }
    return false
  }
  mutating func expr(_ prec: Int = 0) -> Double? {
    var value: Double
    if take("-") {
      guard let x = expr(3) else { return nil }
      value = -x
    } else if take("(") {
      guard let x = expr(), take(")") else { return nil }
      value = x
    } else {
      let start = index
      while index < chars.count && (chars[index].isNumber || chars[index] == ".") { index += 1 }
      guard let x = Double(String(chars[start..<index])) else { return nil }
      value = x
    }
    while index < chars.count {
      let op = chars[index]
      if take("%") {
        value /= 100
        continue
      }
      let p = op == "+" || op == "-" ? 1 : op == "*" || op == "/" ? 2 : op == "^" ? 3 : -1
      if p < prec { break }
      index += 1
      guard let b = expr(op == "^" ? p : p + 1) else { return nil }
      switch op {
      case "+": value += b
      case "-": value -= b
      case "*": value *= b
      case "/": value /= b
      default: value = pow(value, b)
      }
    }
    return value.isFinite ? value : nil
  }
}

let units: [String: (String, Double)] = [
  "m": ("length", 1), "km": ("length", 1000), "cm": ("length", 0.01), "mm": ("length", 0.001),
  "mi": ("length", 1609.344), "ft": ("length", 0.3048), "in": ("length", 0.0254),
  "yd": ("length", 0.9144),
  "kg": ("mass", 1), "g": ("mass", 0.001), "lb": ("mass", 0.45359237), "lbs": ("mass", 0.45359237),
  "oz": ("mass", 0.028349523125),
  "l": ("volume", 1), "ml": ("volume", 0.001), "gal": ("volume", 3.785411784), "min": ("time", 60),
  "s": ("time", 1), "h": ("time", 3600), "day": ("time", 86400),
]
func calculate(_ input: String, _ rates: [String: Double] = [:]) -> String? {
  guard input.count <= 256 else { return nil }
  let words = input.lowercased().split(separator: " ").map(String.init)
  func fmt(_ n: Double) -> String { String(format: "%.10g", n) }
  if words.count == 4, let n = Double(words[0]), n.isFinite, ["in", "to"].contains(words[2]) {
    let a = words[1]
    let b = words[3]
    let out: Double
    if let x = units[a], let y = units[b], x.0 == y.0 {
      out = n * x.1 / y.1
    } else if a == "c" && b == "f" {
      out = n * 1.8 + 32
    } else if a == "f" && b == "c" {
      out = (n - 32) / 1.8
    } else if let x = rates[a], let y = rates[b] {
      out = n * y / x
      return fmt(out) + " " + b.uppercased()
    } else {
      return nil
    }
    return fmt(out) + " " + b
  }
  guard input.contains(where: { "+-*/^%".contains($0) }) else { return nil }
  var parser = Parser(chars: input.filter { !$0.isWhitespace }.map { $0 })
  guard let value = parser.expr(), parser.index == parser.chars.count else { return nil }
  return fmt(value)
}

func parseRates(_ xml: String) -> [String: Double] {
  var rates = ["eur": 1.0]
  for part in xml.components(separatedBy: "currency='").dropFirst() {
    let bits = part.split(separator: "'")
    if bits.count >= 3, let rate = Double(bits[2]), rate > 0 { rates[bits[0].lowercased()] = rate }
  }
  return rates
}
func benchmark(_ path: String) {
  let rates = parseRates("<Cube currency='USD' rate='1.2'/>")
  for line in try! String(contentsOfFile: path, encoding: .utf8).split(separator: "\n") {
    let bits = line.components(separatedBy: "\t")
    precondition((calculate(bits[0], rates) ?? "invalid") == bits[1], bits[0])
  }
  var rank = Rank()
  let prefs = Settings()
  precondition(rank.score("Safari", "a", "sf", prefs) == 10000)
  precondition(rank.score("Safari", "a", "zz", prefs) == nil)
  rank.record("b", "sf", learn: true)
  precondition(
    rank.score("Space Finder", "b", "sf", prefs)! > rank.score("Space Finder", "c", "sf", prefs)!)
  let input = (0..<1000).map { "Application " + String($0) }
  var total = 0
  var samples = [Double]()
  for _ in 0..<101 {
    let start = DispatchTime.now().uptimeNanoseconds
    let scores = input.compactMap { rank.score($0, $0, "ap1", prefs) }.sorted(by: >)
    total += scores.count
    samples.append(Double(DispatchTime.now().uptimeNanoseconds - start) / 1000)
  }
  print("Swift", total, "median µs", samples.sorted()[50])
}
