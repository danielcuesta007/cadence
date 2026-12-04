// StatusButton — writes to the menu-bar button only when something really changed.
//
// Why: Cadence re-rendered the menu-bar button on every dictation state (listening,
// thinking, inserting, done…) and set `toolTip` each time, even to the same "Cadence".
// Setting NSView.toolTip tears down and re-adds AppKit's tooltip tracking area, and a new
// image can resize a variable-length status item. When that happened while the pointer was
// over (or just leaving) the icon, AppKit lost the mouse-exit, so the "Cadence" tooltip
// appeared wherever the pointer was and stayed on screen until Cadence quit.
// Writing only real changes means a normal dictation never touches the tooltip at all.
import AppKit

enum StatusButton {
    static func tooltip(pending: Int) -> String {
        pending > 0 ? "Cadence: \(pending) dictations are only in memory — recover before quitting" : "Cadence"
    }

    /// Sets the tooltip only when it differs. Returns whether it wrote.
    @discardableResult
    static func setToolTip(_ text: String, on button: NSButton) -> Bool {
        guard button.toolTip != text else { return false }
        button.toolTip = text
        return true
    }

    /// Sets the symbol image only when the symbol name changes (`current` is the name last
    /// applied). Returns the name now shown, or nil if the symbol does not exist on this macOS.
    static func setSymbol(_ name: String, label: String, current: String?, on button: NSButton) -> String? {
        if name == current, button.image != nil { return current }
        guard let image = NSImage(systemSymbolName: name, accessibilityDescription: label) else { return nil }
        image.isTemplate = true
        button.image = image
        if !button.title.isEmpty { button.title = "" }
        return name
    }
}

/// `cadence selftest-status`: the menu-bar button is not rewritten when nothing changed.
func runStatusButtonSelftest() -> Int32 {
    final class CountingButton: NSButton {
        var toolTipWrites = 0
        var imageWrites = 0
        override var toolTip: String? {
            get { super.toolTip }
            set { toolTipWrites += 1; super.toolTip = newValue }
        }
        override var image: NSImage? {
            get { super.image }
            set { imageWrites += 1; super.image = newValue }
        }
    }
    var checks: [[String: Any]] = []
    func check(_ name: String, _ pass: Bool) { checks.append(["name": name, "pass": pass]) }

    let button = CountingButton(frame: .zero)
    check("tooltip_plain", StatusButton.tooltip(pending: 0) == "Cadence")
    check("tooltip_pending_warns", StatusButton.tooltip(pending: 2).hasPrefix("Cadence: 2 dictations"))

    check("first_tooltip_writes", StatusButton.setToolTip("Cadence", on: button))
    // A full dictation renders idle → listening → thinking → inserting → done → idle.
    for _ in 0..<5 { StatusButton.setToolTip(StatusButton.tooltip(pending: 0), on: button) }
    check("same_tooltip_never_rewritten", button.toolTipWrites == 1)
    check("changed_tooltip_writes", StatusButton.setToolTip(StatusButton.tooltip(pending: 1), on: button)
          && button.toolTipWrites == 2 && button.toolTip?.hasPrefix("Cadence: 1") == true)

    var shown = StatusButton.setSymbol("mic", label: "idle", current: nil, on: button)
    check("first_symbol_writes", shown == "mic" && button.imageWrites == 1)
    shown = StatusButton.setSymbol("mic", label: "cancelled", current: shown, on: button)
    check("same_symbol_not_rewritten", shown == "mic" && button.imageWrites == 1)
    shown = StatusButton.setSymbol("mic.fill", label: "listening", current: shown, on: button)
    check("changed_symbol_writes", shown == "mic.fill" && button.imageWrites == 2)
    check("missing_symbol_reports_nil",
          StatusButton.setSymbol("not.a.real.symbol.cadence", label: "x", current: shown, on: button) == nil)

    let pass = checks.allSatisfy { $0["pass"] as? Bool == true }
    if let data = try? JSONSerialization.data(withJSONObject: ["pass": pass, "checks": checks], options: [.prettyPrinted, .sortedKeys]),
       let text = String(data: data, encoding: .utf8) { print(text) }
    print("selftest-status: \(checks.filter { $0["pass"] as? Bool == true }.count)/\(checks.count) passed")
    return pass ? 0 : 1
}
