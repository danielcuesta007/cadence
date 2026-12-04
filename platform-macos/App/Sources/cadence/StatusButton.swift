// StatusButton — writes to the menu-bar button only when something really changed.
//
// Why: Cadence re-rendered the menu-bar button on every dictation state (listening,
// thinking, inserting, done…) and set `toolTip` each time, even to the same "Cadence".
// Setting NSView.toolTip tears down and re-adds AppKit's tooltip tracking area, and a new
// image can resize a variable-length status item. When that happened while the pointer was
// over (or just leaving) the icon, AppKit lost the mouse-exit, so the "Cadence" tooltip
// appeared wherever the pointer was and stayed on screen until Cadence quit.
// Writing only real changes means a normal dictation never touches the tooltip at all, and
// the item has a fixed (square) length so icon swaps cannot resize it under the pointer.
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
    /// applied); a new state label on the same symbol only updates the VoiceOver description.
    /// Returns the name now shown, or nil if the symbol does not exist on this macOS.
    static func setSymbol(_ name: String, label: String, current: String?, on button: NSButton) -> String? {
        if name == current, let image = button.image {
            if image.accessibilityDescription != label { image.accessibilityDescription = label }
            return current
        }
        guard let image = NSImage(systemSymbolName: name, accessibilityDescription: label) else { return nil }
        image.isTemplate = true
        button.image = image
        if !button.title.isEmpty { button.title = "" }
        return name
    }

    /// One render of the menu-bar button: tooltip, symbol, and the letter fallback when the
    /// symbol is missing. Every write is skipped when its value is already on the button.
    static func render(state: String, symbol: String, pending: Int, current: String?, on button: NSButton) -> String? {
        setToolTip(tooltip(pending: pending), on: button)
        let shown = setSymbol(symbol, label: state, current: current, on: button)
        if shown == nil {
            if button.image != nil { button.image = nil }
            let letter = String(state.prefix(1).uppercased())
            if button.title != letter { button.title = letter }
        }
        return shown
    }
}

/// `cadence selftest-status`: the menu-bar button is not rewritten when nothing changed.
func runStatusButtonSelftest() -> Int32 {
    final class CountingButton: NSButton {
        var toolTipWrites = 0
        var imageWrites = 0
        var titleWrites = 0
        override var title: String {
            get { super.title }
            set { titleWrites += 1; super.title = newValue }
        }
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
    check("same_symbol_new_label_for_voiceover", button.image?.accessibilityDescription == "cancelled")
    shown = StatusButton.setSymbol("mic.fill", label: "listening", current: shown, on: button)
    check("changed_symbol_writes", shown == "mic.fill" && button.imageWrites == 2)
    check("missing_symbol_reports_nil",
          StatusButton.setSymbol("not.a.real.symbol.cadence", label: "x", current: shown, on: button) == nil)

    // The render step renderState uses: a whole dictation writes the tooltip once.
    let bar = CountingButton(frame: .zero)
    var cur: String?
    for (state, symbol) in [("idle", "mic"), ("listening", "mic.fill"), ("thinking", "ellipsis"),
                            ("inserting", "arrow.down.to.line"), ("done", "checkmark"), ("idle", "mic")] {
        cur = StatusButton.render(state: state, symbol: symbol, pending: 0, current: cur, on: bar)
    }
    check("render_dictation_tooltip_once", bar.toolTipWrites == 1 && bar.toolTip == "Cadence")
    check("render_dictation_symbol_per_change", cur == "mic" && bar.imageWrites == 6)
    let titlesBefore = bar.titleWrites
    cur = StatusButton.render(state: "error", symbol: "not.a.real.symbol.cadence", pending: 0, current: cur, on: bar)
    check("render_missing_symbol_clears_image_shows_letter", cur == nil && bar.image == nil && bar.title == "E")
    _ = StatusButton.render(state: "error", symbol: "not.a.real.symbol.cadence", pending: 0, current: cur, on: bar)
    check("render_missing_symbol_title_not_rewritten", bar.titleWrites == titlesBefore + 1)
    cur = StatusButton.render(state: "idle", symbol: "mic", pending: 0, current: cur, on: bar)
    check("render_recovers_symbol_clears_letter", cur == "mic" && bar.image != nil && bar.title.isEmpty)

    let pass = checks.allSatisfy { $0["pass"] as? Bool == true }
    if let data = try? JSONSerialization.data(withJSONObject: ["pass": pass, "checks": checks], options: [.prettyPrinted, .sortedKeys]),
       let text = String(data: data, encoding: .utf8) { print(text) }
    print("selftest-status: \(checks.filter { $0["pass"] as? Bool == true }.count)/\(checks.count) passed")
    return pass ? 0 : 1
}
