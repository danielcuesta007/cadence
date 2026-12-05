// StatusButton — writes to the menu-bar button only when something really changed.
//
// Why: Cadence re-rendered the menu-bar button on every dictation state (listening,
// thinking, inserting, done…) and set `toolTip` each time, even to the same "Cadence".
// Setting NSView.toolTip tears down and re-adds AppKit's tooltip tracking area, and a new
// image can resize a variable-length status item. When that happened while the pointer was
// over (or just leaving) the icon, AppKit lost the mouse-exit, so the "Cadence" tooltip
// appeared wherever the pointer was and stayed on screen until Cadence quit.
// Writing only real changes (#138) made it rarer but not gone: the icon still swaps on every
// state, and the bubble came back the same day. So the menu-bar button has NO tooltip at all
// now. Nothing is lost: the unsaved-dictations warning lives in the menu (historyNotice), the
// quit alert, and the warning icon; VoiceOver reads the button's accessibility label.
// The item keeps a fixed (square) length so icon swaps cannot resize it under the pointer.
import AppKit

enum StatusButton {
    /// Removes any tooltip from the button (an older build or AppKit default may have set one).
    /// Returns whether it wrote; once cleared it never writes again.
    @discardableResult
    static func clearToolTip(on button: NSButton) -> Bool {
        guard button.toolTip != nil else { return false }
        button.toolTip = nil
        return true
    }

    /// Spoken label for VoiceOver: the state, plus the unsaved-dictations warning.
    /// (A button label overrides the image's description, so the state must be in it.)
    static func accessibilityLabel(state: String, pending: Int) -> String {
        pending > 0 ? "Cadence: \(pending) dictations are only in memory — recover before quitting"
                    : "Cadence, \(state)"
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

    /// One render of the menu-bar button: no tooltip, accessibility label, symbol, and the letter fallback when the
    /// symbol is missing. Every write is skipped when its value is already on the button.
    static func render(state: String, symbol: String, pending: Int, current: String?, on button: NSButton) -> String? {
        clearToolTip(on: button)
        let label = accessibilityLabel(state: state, pending: pending)
        if button.accessibilityLabel() != label { button.setAccessibilityLabel(label) }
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
    check("label_says_state", StatusButton.accessibilityLabel(state: "listening", pending: 0) == "Cadence, listening")
    check("label_pending_warns", StatusButton.accessibilityLabel(state: "idle", pending: 2).hasPrefix("Cadence: 2 dictations"))

    check("fresh_button_no_tooltip_write", !StatusButton.clearToolTip(on: button) && button.toolTipWrites == 0)
    button.toolTip = "Cadence"   // as an older build left it
    check("leftover_tooltip_cleared", StatusButton.clearToolTip(on: button) && button.toolTip == nil)
    for _ in 0..<5 { StatusButton.clearToolTip(on: button) }
    check("cleared_tooltip_never_rewritten", button.toolTipWrites == 2)

    var shown = StatusButton.setSymbol("mic", label: "idle", current: nil, on: button)
    check("first_symbol_writes", shown == "mic" && button.imageWrites == 1)
    shown = StatusButton.setSymbol("mic", label: "cancelled", current: shown, on: button)
    check("same_symbol_not_rewritten", shown == "mic" && button.imageWrites == 1)
    check("same_symbol_new_label_for_voiceover", button.image?.accessibilityDescription == "cancelled")
    shown = StatusButton.setSymbol("mic.fill", label: "listening", current: shown, on: button)
    check("changed_symbol_writes", shown == "mic.fill" && button.imageWrites == 2)
    check("missing_symbol_reports_nil",
          StatusButton.setSymbol("not.a.real.symbol.cadence", label: "x", current: shown, on: button) == nil)

    // The render step renderState uses: a whole dictation never sets a tooltip.
    let bar = CountingButton(frame: .zero)
    var cur: String?
    for (state, symbol) in [("idle", "mic"), ("listening", "mic.fill"), ("thinking", "ellipsis"),
                            ("inserting", "arrow.down.to.line"), ("done", "checkmark"), ("idle", "mic")] {
        cur = StatusButton.render(state: state, symbol: symbol, pending: 0, current: cur, on: bar)
    }
    check("render_dictation_no_tooltip", bar.toolTipWrites == 0 && bar.toolTip == nil)
    check("render_dictation_voiceover_label", bar.accessibilityLabel() == "Cadence, idle")
    check("render_dictation_symbol_per_change", cur == "mic" && bar.imageWrites == 6)
    cur = StatusButton.render(state: "idle", symbol: "exclamationmark.triangle", pending: 3, current: cur, on: bar)
    check("render_pending_warns_voiceover_not_tooltip",
          bar.toolTip == nil && bar.accessibilityLabel()?.hasPrefix("Cadence: 3") == true)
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
