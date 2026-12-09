import QtQuick
import QtQuick.Controls
import Tessera

// One framed, rounded pill split into three panes by hairlines:
//   left:   + >_  (new terminal tab)
//   middle: + ▤   (new notebook tab)
//   right:  ⌄     (profiles, shells and SSH menu)
Item {
    id: sb
    property string terminalTip: ""
    property string notebookTip: ""
    property string menuTip: ""
    property bool menuOpen: false
    signal terminalClicked()
    signal notebookClicked()
    signal menuClicked()
    readonly property Item menuAnchor: menuPane

    readonly property real r: 5
    readonly property real paneW: 34
    readonly property real menuW: 16
    implicitWidth: paneW * 2 + menuW
    implicitHeight: 20

    // Solid colors (mixed over the bar), so the pieces of a pane's fill
    // never show where they overlap.
    readonly property color frame: Theme.mix(Theme.chrome, Theme.fg, Theme.dark ? 0.16 : 0.18)
    readonly property color base: Theme.mix(Theme.chrome, Theme.fg, Theme.dark ? 0.04 : 0.03)
    readonly property color lit: Theme.mix(Theme.chrome, Theme.fg, Theme.dark ? 0.10 : 0.07)
    readonly property color down: Theme.mix(Theme.chrome, Theme.fg, Theme.dark ? 0.16 : 0.12)

    // The pill.
    Rectangle {
        anchors.fill: parent
        radius: sb.r
        color: sb.base
        border.width: 1
        border.color: sb.frame
    }

    // A pane's fill: rounded on outer edge(s) only, square where it meets a hairline.
    // side: "left", "middle", or "right"
    component PaneFill: Item {
        id: pf
        property string side: "middle"
        property color fill: "transparent"
        anchors.fill: parent
        anchors.topMargin: 1
        anchors.bottomMargin: 1
        anchors.leftMargin: side === "left" ? 1 : 0
        anchors.rightMargin: side === "right" ? 1 : 0
        Rectangle {
            anchors.fill: parent
            radius: pf.side === "middle" ? 0 : sb.r - 1
            color: pf.fill
        }
        Rectangle {
            visible: pf.side !== "middle"
            width: sb.r
            height: parent.height
            x: pf.side === "left" ? parent.width - width : 0
            color: pf.fill
        }
    }

    component Glyph: Canvas {
        id: g
        property string kind: "plus"
        property color ink: Theme.textDim
        width: 12; height: 12
        renderStrategy: Canvas.Immediate
        onInkChanged: requestPaint()
        onKindChanged: requestPaint()
        onPaint: {
            const c = getContext("2d")
            c.reset()
            c.strokeStyle = ink
            c.lineWidth = 1.4
            c.scale(12 / 14, 12 / 14)
            c.lineCap = "round"
            c.lineJoin = "round"
            c.beginPath()
            if (kind === "plus") {
                c.moveTo(7, 2.5); c.lineTo(7, 11.5)
                c.moveTo(2.5, 7); c.lineTo(11.5, 7)
            } else if (kind === "terminal") {
                // >_
                c.moveTo(2.5, 4); c.lineTo(6, 7); c.lineTo(2.5, 10)
                c.moveTo(7.5, 11); c.lineTo(12, 11)
            } else if (kind === "notebook") {
                // a page of cells: a frame, two cell lines
                c.rect(2.5, 2, 9, 10.5)
                c.moveTo(4.5, 5.5); c.lineTo(9.5, 5.5)
                c.moveTo(4.5, 9); c.lineTo(9.5, 9)
            } else {
                c.moveTo(4, 5.5); c.lineTo(7, 8.5); c.lineTo(10, 5.5)
            }
            c.stroke()
        }
    }

    // 1. Terminal pane (+ >_)
    Item {
        id: terminalPane
        x: 0; y: 0
        width: sb.paneW
        height: sb.height
        PaneFill {
            side: "left"
            fill: termTap.pressed ? sb.down : (termHover.hovered ? sb.lit : sb.base)
        }
        Row {
            anchors.centerIn: parent
            spacing: 1
            Glyph { kind: "plus"; ink: termHover.hovered ? Theme.text : Theme.textDim }
            Glyph { kind: "terminal"; ink: termHover.hovered ? Theme.text : Theme.textDim }
        }
        HoverHandler { id: termHover }
        TapHandler { id: termTap; onTapped: sb.terminalClicked() }
        ToolTip.visible: termHover.hovered && sb.terminalTip !== ""
        ToolTip.text: sb.terminalTip
        ToolTip.delay: 700
    }

    // Hairline between terminal and notebook panes.
    Rectangle {
        x: sb.paneW - 0.5
        y: 4
        width: 1
        height: sb.height - 8
        color: sb.frame
    }

    // 2. Notebook pane (+ ▤)
    Item {
        id: notebookPane
        x: sb.paneW; y: 0
        width: sb.paneW
        height: sb.height
        PaneFill {
            side: "middle"
            fill: nbTap.pressed ? sb.down : (nbHover.hovered ? sb.lit : sb.base)
        }
        Row {
            anchors.centerIn: parent
            spacing: 1
            Glyph { kind: "plus"; ink: nbHover.hovered ? Theme.text : Theme.textDim }
            Glyph { kind: "notebook"; ink: nbHover.hovered ? Theme.text : Theme.textDim }
        }
        HoverHandler { id: nbHover }
        TapHandler { id: nbTap; onTapped: sb.notebookClicked() }
        ToolTip.visible: nbHover.hovered && sb.notebookTip !== ""
        ToolTip.text: sb.notebookTip
        ToolTip.delay: 700
    }

    // Hairline between notebook and menu panes.
    Rectangle {
        x: sb.paneW * 2 - 0.5
        y: 4
        width: 1
        height: sb.height - 8
        color: sb.frame
    }

    // 3. Dropdown chevron pane (⌄)
    Item {
        id: menuPane
        x: sb.paneW * 2; y: 0
        width: sb.menuW
        height: sb.height
        PaneFill {
            side: "right"
            fill: menuTap.pressed || sb.menuOpen ? sb.down : (menuHover.hovered ? sb.lit : sb.base)
        }
        Glyph {
            anchors.centerIn: parent
            anchors.horizontalCenterOffset: -0.5
            kind: "chevron"
            ink: menuHover.hovered || sb.menuOpen ? Theme.text : Theme.textDim
        }
        HoverHandler { id: menuHover }
        TapHandler { id: menuTap; onTapped: sb.menuClicked() }
        ToolTip.visible: menuHover.hovered && sb.menuTip !== "" && !sb.menuOpen
        ToolTip.text: sb.menuTip
        ToolTip.delay: 700
    }
}
