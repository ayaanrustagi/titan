import SwiftUI
func dump(_ name: String, _ path: Path) {
  var pts: [[Double]] = [], last = CGPoint.zero, out: [String] = []
  func flush() { if pts.count > 2 { out.append("[" + pts.map { "[\($0[0]),\($0[1])]" }.joined(separator: ",") + "]") }; pts = [] }
  func add(_ p: CGPoint) { pts.append([Double(p.x), Double(p.y)]); last = p }
  path.forEach { e in
    switch e {
    case .move(let p): flush(); add(p)
    case .line(let p): add(p)
    case .quadCurve(let p, let c): let a = last; for i in 1...24 { let t = Double(i)/24, u = 1-t; add(CGPoint(x: u*u*a.x+2*u*t*c.x+t*t*p.x, y: u*u*a.y+2*u*t*c.y+t*t*p.y)) }
    case .curve(let p, let c, let d): let a = last; for i in 1...40 { let t = Double(i)/40, u = 1-t; add(CGPoint(x: u*u*u*a.x+3*u*u*t*c.x+3*u*t*t*d.x+t*t*t*p.x, y: u*u*u*a.y+3*u*u*t*c.y+3*u*t*t*d.y+t*t*t*p.y)) }
    case .closeSubpath: flush()
    }
  }
  flush()
  print("\"\(name)\":[\(out.joined(separator: ","))]", terminator: "")
}
print("{", terminator: ""); dump("shell", Helmet.shell); print(",", terminator: ""); dump("inside", Helmet.inside); print("}")
