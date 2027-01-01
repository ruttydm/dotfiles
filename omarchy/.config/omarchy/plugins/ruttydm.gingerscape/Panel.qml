import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "Model.js" as Model

// T3 Code sessions on every box. On the bar: a pickaxe and how many are at work, and a yellow
// mark with how many need you. Click for the list, where a click opens that session in T3;
// right-click for the map (the Gingerscape app, apps/gingerscape).
//
// It starts no process and asks no box anything: `gingerscape feed` (a user service) keeps one
// small file up to date, and this reads it in-process every two seconds. Without that file the
// widget takes no room on the bar.
Panel {
  id: root
  moduleName: "ruttydm.gingerscape"
  ipcTarget: "ruttydm.gingerscape"

  readonly property string statePath: (Quickshell.env("XDG_RUNTIME_DIR") || (Quickshell.env("HOME") || "") + "/.cache") + "/gingerscape/state.json"
  readonly property string openMap: "omarchy-launch-or-focus biz.gingermedia.gingerscape \"uwsm-app -- $HOME/.local/bin/gingerscape\""

  property string raw: ""
  property var world: null
  property real now: Date.now() / 1000

  readonly property string atWork: Model.atWork(world, now)
  readonly property int needs: Model.needs(world, now)
  readonly property var groups: opened ? Model.groups(world, now) : []
  readonly property var rows: Model.flat(groups)
  readonly property string troubleText: Model.trouble(world, now)

  property int cursorIndex: 0
  property bool cursorActive: false

  readonly property color fg: bar ? bar.foreground : Commons.Color.foreground
  readonly property color dim: Qt.darker(fg, 1.55)
  readonly property color urgent: bar ? bar.urgent : Commons.Color.urgent
  readonly property color yellow: "#ffd75e"
  readonly property bool vertical: bar ? bar.vertical : false
  readonly property string fontFamily: bar ? bar.fontFamily : Style.font.family
  readonly property color hoverFill: bar ? Style.hoverFillFor(bar.foreground, Commons.Color.accent) : "transparent"
  readonly property color selectedFill: bar ? Style.selectedFillFor(bar.foreground, Commons.Color.accent) : "transparent"
  readonly property real openPanelIndicatorWidth: label.implicitWidth

  visible: world !== null
  implicitWidth: visible ? button.implicitWidth : 0
  implicitHeight: visible ? button.implicitHeight : 0

  function read() {
    stateFile.reload()
    root.now = Date.now() / 1000
    var text = stateFile.text()
    if (text === root.raw) return
    root.raw = text
    root.world = Model.parse(text)
    root.cursorIndex = Math.max(0, Math.min(root.cursorIndex, root.rows.length - 1))
  }

  function activate(row) {
    if (!row) return
    Qt.openUrlExternally(row.url)
    root.close()
  }

  function showMap() {
    if (root.bar) root.bar.run(root.openMap)
    root.close()
  }

  function moveCursor(delta) {
    if (root.rows.length === 0) return
    if (root.cursorActive) root.cursorIndex = Math.max(0, Math.min(root.rows.length - 1, root.cursorIndex + delta))
    root.cursorActive = true
  }

  onOpenedChanged: {
    if (!opened) return
    root.cursorActive = false
    root.cursorIndex = 0
    root.read()
  }

  FileView { id: stateFile; path: root.statePath; blockLoading: true; printErrors: false }

  Timer {
    interval: 2000
    running: true
    repeat: true
    triggeredOnStart: true
    onTriggered: root.read()
  }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: Model.ICON + (root.atWork ? " " + root.atWork : "")
    labelVisible: false
    fixedWidth: root.vertical ? -1 : Math.ceil(label.implicitWidth + Style.spaceReal(7.5) * 2)
    tooltipText: root.opened ? "" : Model.tooltip(root.world, root.now)
    horizontalMargin: 7.5
    verticalPadding: 6
    fontSize: 12

    Row {
      id: label
      anchors.centerIn: parent
      spacing: Style.space(5)
      scale: button.pressScale

      Text {
        anchors.verticalCenter: parent.verticalCenter
        textFormat: Text.PlainText
        text: root.vertical && root.needs > 0 ? "" : button.text
        visible: text !== ""
        color: root.barForeground
        font.family: button.fontFamily
        font.pixelSize: button.fontSize
        font.bold: root.atWork !== ""
        renderType: Text.NativeRendering
      }

      // Dark on yellow, so it reads over any wallpaper.
      Rectangle {
        visible: root.needs > 0
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(height, mark.implicitWidth + Style.space(8))
        height: mark.implicitHeight + Style.space(2)
        radius: height / 2
        color: root.yellow

        Text {
          id: mark
          anchors.centerIn: parent
          textFormat: Text.PlainText
          text: root.needs + "!"
          color: "#241c08"
          font.family: button.fontFamily
          font.pixelSize: button.fontSize - 1
          font.bold: true
          renderType: Text.NativeRendering
        }
      }
    }

    onPressed: function(b) {
      if (b === Qt.RightButton) root.showMap()
      else if (b === Qt.LeftButton) root.toggle()
    }
  }

  // `omarchy-shell ruttydm.gingerscape.bar toggle`, for a keybinding.
  IpcHandler {
    target: "ruttydm.gingerscape.bar"
    function open(): void { if (!root.opened) root.toggle() }
    function close(): void { root.close() }
    function toggle(): void { root.toggle() }
    function map(): void { root.showMap() }
  }

  KeyboardPanel {
    id: panel
    anchorItem: button
    owner: root
    bar: root.bar
    open: root.opened
    focusTarget: panel.loadedContent
    contentWidth: panel.fittedContentWidth(Style.space(420))
    contentHeight: panel.fittedContentHeight(panel.loadedContentHeight)

    content: PanelKeyCatcher {
      anchors.fill: parent
      implicitHeight: column.implicitHeight
      onMoveRequested: function(dx, dy) { if (dy !== 0) root.moveCursor(dy) }
      onActivateRequested: if (root.cursorActive) root.activate(root.rows[root.cursorIndex])
      onCloseRequested: root.close()
      onTabRequested: function(direction) { root.switchPanel(direction) }
      onTextKey: function(t) { if (t === "m" || t === "M") root.showMap() }

      Flickable {
        anchors.fill: parent
        contentWidth: width
        contentHeight: column.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height

        Column {
          id: column
          width: parent.width
          spacing: Style.space(12)

          Item {
            width: parent.width
            implicitHeight: Math.max(title.implicitHeight, mapButton.implicitHeight)

            PlainText {
              id: title
              anchors.left: parent.left
              anchors.verticalCenter: parent.verticalCenter
              text: "Gingerscape"
              font.pixelSize: Style.font.title
              font.bold: true
            }

            Rectangle {
              id: mapButton
              anchors.right: parent.right
              anchors.verticalCenter: parent.verticalCenter
              implicitWidth: mapText.implicitWidth + Style.space(20)
              implicitHeight: mapText.implicitHeight + Style.space(10)
              radius: Style.space(6)
              color: mapMouse.containsMouse ? Qt.lighter(root.yellow, 1.12) : root.yellow

              PlainText {
                id: mapText
                anchors.centerIn: parent
                text: "Open the map"
                color: "#241c08"
                font.pixelSize: Style.font.bodySmall
                font.bold: true
              }

              MouseArea {
                id: mapMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.showMap()
              }
            }
          }

          PlainText {
            width: parent.width
            text: Model.summary(root.world)
            color: root.dim
            font.pixelSize: Style.font.bodySmall
            wrapMode: Text.Wrap
          }

          PlainText {
            visible: root.troubleText !== ""
            width: parent.width
            text: root.troubleText
            color: root.urgent
            font.pixelSize: Style.font.bodySmall
            wrapMode: Text.Wrap
          }

          Repeater {
            model: root.groups

            Column {
              id: group
              required property var modelData
              width: column.width
              spacing: Style.space(2)

              PanelSectionHeader {
                text: group.modelData.title + "  " + group.modelData.count
                foreground: root.fg
                fontFamily: root.fontFamily
              }

              Repeater {
                model: group.modelData.rows
                SessionRow {
                  required property var modelData
                  width: group.width
                  session: modelData
                }
              }

              PlainText {
                visible: group.modelData.more > 0
                leftPadding: Style.space(26)
                text: "and " + group.modelData.more + " more on the map"
                color: root.dim
                font.pixelSize: Style.font.bodySmall
              }
            }
          }
        }
      }
    }
  }

  component PlainText: Text {
    textFormat: Text.PlainText
    color: root.fg
    font.family: root.fontFamily
    font.pixelSize: Style.font.body
    elide: Text.ElideRight
  }

  component SessionRow: Item {
    id: row
    property var session: ({})
    implicitHeight: lines.implicitHeight + Style.space(10)

    Rectangle {
      anchors.fill: parent
      radius: Style.space(6)
      color: root.cursorActive && root.cursorIndex === row.session.index ? root.selectedFill : (mouse.containsMouse ? root.hoverFill : "transparent")
    }

    Rectangle {
      id: robe
      x: Style.space(8)
      y: lines.y + Style.space(4)
      width: Style.space(9)
      height: width
      radius: Style.space(2)
      color: row.session.robe
      border.width: 1
      border.color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.35)
    }

    Column {
      id: lines
      anchors.left: robe.right
      anchors.leftMargin: Style.space(9)
      anchors.right: helpers.left
      anchors.rightMargin: Style.space(8)
      anchors.verticalCenter: parent.verticalCenter

      PlainText { width: parent.width; text: row.session.title }
      PlainText { width: parent.width; text: row.session.line; color: root.dim; font.pixelSize: Style.font.bodySmall }
    }

    PlainText {
      id: helpers
      anchors.right: parent.right
      anchors.rightMargin: Style.space(8)
      anchors.verticalCenter: parent.verticalCenter
      text: row.session.helpers > 0 ? "+" + row.session.helpers : ""
      font.bold: true
    }

    MouseArea {
      id: mouse
      anchors.fill: parent
      hoverEnabled: true
      cursorShape: Qt.PointingHandCursor
      onClicked: root.activate(row.session)
    }
  }
}
