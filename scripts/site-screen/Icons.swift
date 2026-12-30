import AppKit
import UniformTypeIdentifiers

@MainActor
enum Icons {
    private typealias MakeDated = @convention(c) (AnyObject, Selector, NSDate, NSCalendar, Int) -> Unmanaged<AnyObject>
    private typealias MakeImage = @convention(c) (AnyObject, Selector, AnyObject) -> Unmanaged<NSImage>

    /// Calendar shows the date in the Dock. The system draws that icon itself, if it is asked for a day.
    static func calendar(year: Int, month: Int, day: Int) -> NSImage {
        for name in ["IconServices", "CalendarUIKit"] {
            dlopen("/System/Library/PrivateFrameworks/\(name).framework/\(name)", RTLD_NOW)
        }
        let days = Calendar(identifier: .gregorian)
        let alloc = Selector(("alloc")), make = Selector(("initWithDate:calendar:format:"))
        let draw = Selector(("initWithISIcon:"))
        guard let date = days.date(from: DateComponents(year: year, month: month, day: day, hour: 12)),
              let kind = NSClassFromString("ISIcon") as? NSObject.Type,
              let empty = kind.perform(alloc)?.takeUnretainedValue(),
              let blank = (NSImage.self as AnyObject).perform(alloc)?.takeUnretainedValue()
        else { return plainCalendar }
        let dated = unsafeBitCast(empty.method(for: make), to: MakeDated.self)(empty, make, date as NSDate, days as NSCalendar, 0)
        let image = unsafeBitCast((blank as! NSObject).method(for: draw), to: MakeImage.self)(blank, draw, dated.takeUnretainedValue())
        return image.takeUnretainedValue()
    }

    private static var plainCalendar: NSImage { NSWorkspace.shared.icon(forFile: "/System/Applications/Calendar.app") }

    /// The blue folder with the arrow. Only the icon that the system gives to this folder, nothing that is in it.
    static var downloads: NSImage {
        let folder = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first
        return NSWorkspace.shared.icon(forFile: folder?.path ?? "/System/Library/CoreServices")
    }

    static func type(_ name: String) -> NSImage {
        UTType(name).map { NSWorkspace.shared.icon(for: $0) } ?? NSImage()
    }
}
