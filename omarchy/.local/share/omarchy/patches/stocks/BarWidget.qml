import QtQuick
import Quickshell.Io
import qs.Commons
import qs.Ui
import "Model.js" as Model

// One quote on the bar, swapping in place. A scrolling tape is hard to read
// and runs into the clock; holding each symbol still keeps the color obvious.
// Panel plumbing follows omarchy.weather / omarchy.clock so
// `omarchy-shell shell summon|hide|toggle io.github.5d0tal1gat0r.stocks`
// route here through the bar's open/close/opened contract.
BarWidget {
  id: root
  moduleName: "io.github.5d0tal1gat0r.stocks"

  // 0 pins the current symbol. Anything else is how long each quote stays.
  readonly property int cycleSeconds: Model.cycleSeconds(setting("cycleSeconds", 15), 15)

  property int cycleIndex: 0
  property bool pausedByUser: false

  function injectPanel() {
    var target = panelLoader.item
    if (!target) return
    if ("bar" in target) target.bar = root.bar
    if ("settings" in target) target.settings = root.settings
    if ("anchorItem" in target) target.anchorItem = button
    if ("hostWidget" in target) target.hostWidget = root
  }

  function refresh() {
    if (panelLoader.item && panelLoader.item.refresh) panelLoader.item.refresh()
  }

  function togglePanel() {
    if (panelLoader.item && panelLoader.item.toggle) panelLoader.item.toggle()
  }

  function togglePause() {
    pausedByUser = !pausedByUser
  }

  readonly property bool opened: panelLoader.item ? panelLoader.item.opened === true : false

  function open() {
    if (panelLoader.item && panelLoader.item.open) panelLoader.item.open()
  }

  function close() {
    if (panelLoader.item && panelLoader.item.close) panelLoader.item.close()
  }

  readonly property bool popoutSwitchClosing: panelLoader.item ? panelLoader.item.popoutSwitchClosing === true : false

  function closeForPopoutSwitch() {
    if (panelLoader.item) panelLoader.item.closeForPopoutSwitch()
  }

  readonly property var tapeItems: panelLoader.item ? panelLoader.item.tapeItems : []
  readonly property color upColor: panelLoader.item ? panelLoader.item.upColor : "#a9b665"
  readonly property color downColor: panelLoader.item ? panelLoader.item.downColor : "#ea6962"

  readonly property string fallbackText: panelLoader.item
    ? (root.vertical ? panelLoader.item.verticalText : panelLoader.item.label)
    : ""

  readonly property var currentItem: {
    var items = tapeItems || []
    if (!items.length) return null
    var i = cycleIndex % items.length
    if (i < 0) i += items.length
    return items[i]
  }

  // Yahoo symbols are accurate and ugly. The pill uses the name you'd say.
  function displayName(symbol) {
    var key = String(symbol || "").toUpperCase()
    var names = {
      "^GSPC": "S&P",
      "EURUSD=X": "EUR/USD",
      "EURTHB=X": "EUR/THB",
      "JPGL.DE": "JPGL"
    }
    return names[key] || key
  }

  function longName(symbol) {
    var key = String(symbol || "").toUpperCase()
    var names = {
      "^GSPC": "S&P 500",
      "TSLA": "Tesla",
      "SPCX": "SpaceX",
      "SPYI": "NEOS S&P 500 High Income",
      "JPGL.DE": "JPMorgan Global Equity Multi-Factor",
      "EURUSD=X": "Euro / US dollar",
      "EURTHB=X": "Euro / Thai baht",
      "ASTS": "AST SpaceMobile"
    }
    return names[key] || displayName(key)
  }

  function shownText(item) {
    if (!item) return ""
    var raw = String(item.text || "")
    var symbol = String(item.symbol || "")
    var name = displayName(symbol)
    var text = symbol && raw.toUpperCase().indexOf(symbol.toUpperCase()) === 0
      ? name + raw.substring(symbol.length)
      : raw
    // The ETF price is euros. FX pairs already say which currency the number is.
    if (symbol.toUpperCase() === "JPGL.DE") text = text.replace(name + " ", name + " €")
    return text
  }

  // "TSLA 386.47 ▲3.41%" → name and price, then the move. Only the move is tinted.
  function quoteParts(text) {
    var full = String(text || "")
    var marks = [" ▲", " ▼", " •"]
    for (var i = 0; i < marks.length; i++) {
      var at = full.lastIndexOf(marks[i])
      if (at !== -1) return { lead: full.substring(0, at + 1), change: full.substring(at + 1) }
    }
    return { lead: full, change: "" }
  }

  readonly property var currentParts: quoteParts(currentItem ? shownText(currentItem) : fallbackText)
  readonly property string currentLead: currentParts.lead
  readonly property string currentChange: currentParts.change
  readonly property string currentText: currentLead + currentChange
  readonly property color currentColor: {
    if (!currentItem) return button.foreground
    if (currentItem.down) return downColor
    if (currentItem.up) return upColor
    return button.foreground
  }
  readonly property string quoteTooltip: currentItem ? longName(currentItem.symbol) : ""

  readonly property string symbolKey: {
    var items = tapeItems || []
    var names = []
    for (var i = 0; i < items.length; i++) names.push(String(items[i].symbol || ""))
    return names.join("|")
  }

  function advance(step) {
    var n = tapeItems ? tapeItems.length : 0
    if (n < 1) return
    cycleIndex = (cycleIndex + step + n) % n
    cycleTimer.restart()
  }

  // The chart should be the quote that was on the bar, not whichever row
  // was selected last time the panel was opened.
  function syncSelection() {
    var panel = panelLoader.item
    var item = currentItem
    if (!panel || !item || !panel.shownQuotes) return
    var want = String(item.symbol || "").toUpperCase()
    var quotes = panel.shownQuotes
    for (var i = 0; i < quotes.length; i++) {
      if (String(quotes[i].symbol || "").toUpperCase() === want) {
        panel.selectedIndex = i
        return
      }
    }
  }

  onSymbolKeyChanged: sizer.widest = 0

  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  onBarChanged: injectPanel()
  onSettingsChanged: injectPanel()

  Loader {
    id: panelLoader
    active: true
    source: Qt.resolvedUrl("Panel.qml")
    visible: false
    onLoaded: {
      root.injectPanel()
      Qt.callLater(root.injectPanel)
    }
  }

  IpcHandler {
    target: "io.github.5d0tal1gat0r.stocks"

    function refresh(): void { root.broadcast("refresh") }
    function pause(): void { root.broadcast("togglePause") }
    function open(): void { root.open() }
    function close(): void { root.close() }
    function show(): void { root.open() }
    function hide(): void { root.close() }
    function toggle(): void { root.togglePanel() }
  }

  Timer {
    id: cycleTimer
    interval: Math.max(1, root.cycleSeconds) * 1000
    repeat: true
    running: root.cycleSeconds > 0
      && (root.tapeItems ? root.tapeItems.length : 0) > 1
      && !root.opened
      && !root.pausedByUser
      && !button.tooltipHovered
    onTriggered: root.advance(1)
  }

  // Hidden copies of every label. The pill stays as wide as the longest one
  // so a rotation does not shove the clock.
  Item {
    id: sizer
    visible: false
    width: 0
    height: 0
    property real widest: 0

    Repeater {
      model: root.tapeItems

      Text {
        required property var modelData
        text: root.shownText(modelData)
        font.family: button.fontFamily
        font.pixelSize: button.fontSize
        textFormat: Text.PlainText
        onImplicitWidthChanged: if (implicitWidth > sizer.widest) sizer.widest = implicitWidth
        Component.onCompleted: if (implicitWidth > sizer.widest) sizer.widest = implicitWidth
      }
    }
  }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: root.currentText
    tooltipText: root.quoteTooltip
    labelVisible: false
    hasVisualContent: root.currentText !== ""
    fixedWidth: sizer.widest > 0 ? sizer.widest + scaledHorizontalMargin * 2 : -1

    onPressed: function(b) {
      if (b === Qt.MiddleButton) root.refresh()
      else if (b === Qt.RightButton) root.advance(1)
      else {
        root.syncSelection()
        root.togglePanel()
      }
    }

    Row {
      anchors.centerIn: parent
      spacing: 0

      Text {
        text: root.currentLead
        textFormat: Text.PlainText
        color: button.foreground
        font.family: button.fontFamily
        font.pixelSize: button.fontSize
        renderType: Text.NativeRendering
      }

      Text {
        text: root.currentChange
        textFormat: Text.PlainText
        color: root.currentColor
        font.family: button.fontFamily
        font.pixelSize: button.fontSize
        renderType: Text.NativeRendering
        visible: text !== ""

        Behavior on color {
          ColorAnimation { duration: 140; easing.type: Easing.OutCubic }
        }
      }
    }
  }
}
