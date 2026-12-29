// Stops the freeze when the window comes back to the front in the middle of an animation.
import AppKit
import ObjectiveC

/// macOS looks for a password field around the text box whenever the box or its window gets the
/// keyboard. On macOS 27 that search never ends if SwiftUI is still replacing the views it walks
/// through, which happens when a task opens another app over this window. There is no public setting
/// to turn it off, so the search is replaced by nothing, in this app only. Nothing here is a login.
@MainActor
enum PasswordCheck {
    private static let search = NSSelectorFromString("_showPasswordAutoFillIfNecessaryForView:withCompletionHandler:")

    /// Returns false on a macOS that does this in another way. Nothing changes then.
    @discardableResult
    static func turnOff() -> Bool {
        guard let controller = NSClassFromString("NSAutoFillHeuristicController"),
              let method = class_getInstanceMethod(controller, search),
              let types = method_getTypeEncoding(method), String(cString: types) == "v32@0:8@16@?24"
        else {
            NSLog("Titan: the password check of this macOS is unknown and stays on.")
            return false
        }
        let nothing: @convention(block) (AnyObject, AnyObject?, AnyObject?) -> Void = { _, _, _ in }
        method_setImplementation(method, imp_implementationWithBlock(nothing))
        return true
    }
}
