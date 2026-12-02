import QtQuick
import Quickshell
import Quickshell.Io
import qs.Ui

// Sun while the light theme is on, moon while the dark theme is on.
// Click swaps them and keeps that choice until the next sunrise or sunset
// at the weather location. Right-click follows the sun again. The accent
// color means the choice is pinned; the normal bar color means it is automatic.
BarWidget {
  id: root
  moduleName: "ruttydm.appearance"

  property string polarity: "light"
  property bool held: false
  property string tip: "Light or dark"

  function refresh() {
    if (!statusProc.running) statusProc.running = true
  }

  function applyStatus(raw) {
    var parsed
    try {
      parsed = JSON.parse(raw)
    } catch (e) {
      return
    }
    if (!parsed) return
    if (parsed.polarity === "light" || parsed.polarity === "dark") root.polarity = parsed.polarity
    root.held = parsed.held === true
    if (parsed.tooltip) root.tip = parsed.tooltip
  }

  function runAppearance(args) {
    if (actionProc.running) return
    actionProc.command = ["omarchy-appearance-auto"].concat(args)
    actionProc.running = true
  }

  function toggle() {
    root.polarity = root.polarity === "light" ? "dark" : "light"
    root.held = true
    root.tip = root.polarity === "light" ? "Switching to light" : "Switching to dark"
    runAppearance(["--toggle"])
  }

  function followSun() {
    root.held = false
    root.tip = "Following the sun"
    runAppearance(["--auto"])
  }

  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  Component.onCompleted: refresh()

  Timer {
    interval: 60 * 1000
    running: true
    repeat: true
    onTriggered: root.refresh()
  }

  FileView {
    path: (Quickshell.env("XDG_STATE_HOME") || (Quickshell.env("HOME") + "/.local/state")) + "/omarchy/current/theme.name"
    watchChanges: true
    onFileChanged: root.refresh()
  }

  Process {
    id: statusProc
    command: ["omarchy-appearance-auto", "--status", "--json"]
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: root.applyStatus(text)
    }
  }

  Process {
    id: actionProc
    onExited: root.refresh()
  }

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: root.polarity === "dark" ? "\uf186" : "\uf185"
    active: root.held
    tooltipText: root.tip
    onPressed: function(button) {
      if (button === Qt.RightButton) root.followSun()
      else root.toggle()
    }
  }
}
