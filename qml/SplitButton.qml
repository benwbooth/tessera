import QtQuick
import QtQuick.Controls
import Tessera

// One control with two panes: the main action on the left (+, a new tab)
// and a menu on the right (the chevron). A framed, rounded pill split by a
// hairline; each pane lights up on its own when pointed at or pressed.
Item {
    id: sb
    property string mainTip: ""
    property string menuTip: ""
    property bool menuOpen: false
    property bool showMenu: true
    // (A small mark beside the +: what it makes. "" none, "terminal" >_,
    // "notebook" a page of cells.)
    property string mainKind: ""
    signal mainClicked()
    signal mainRightClicked()
    signal menuClicked()
    readonly property Item menuAnchor: menuPane

    readonly property real r: 5
    implicitWidth: (mainKind !== "" ? 35 : 23) + (showMenu ? 15 : 0)
    implicitHeight: 20

    // Solid colors (mixed over the bar), so the two pieces of a pane's fill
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

    // A pane's fill: rounded on the outside, square where it meets the other.
    component PaneFill: Item {
        id: pf
        property bool leftSide: true
        property color fill: "transparent"
        anchors.fill: parent
        anchors.margins: 1
        Rectangle { anchors.fill: parent; radius: sb.r - 1; color: pf.fill }
        Rectangle {
            visible: sb.showMenu
            width: sb.r; height: parent.height
            x: pf.leftSide ? parent.width - width : 0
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

    Item {
        id: mainPane
        x: 0; y: 0
        width: sb.showMenu ? sb.width - menuPane.width : sb.width
        height: sb.height
        PaneFill {
            leftSide: true
            fill: mainTap.pressed ? sb.down : (mainHover.hovered ? sb.lit : sb.base)
        }
        Row {
            anchors.centerIn: parent
            spacing: 1
            Glyph {
                kind: "plus"
                ink: mainHover.hovered ? Theme.text : Theme.textDim
            }
            Glyph {
                visible: sb.mainKind !== ""
                kind: sb.mainKind
                ink: mainHover.hovered ? Theme.text : Theme.textDim
            }
        }
        HoverHandler { id: mainHover }
        TapHandler { id: mainTap; onTapped: sb.mainClicked() }
        TapHandler { acceptedButtons: Qt.RightButton; onTapped: sb.mainRightClicked() }
        ToolTip.visible: mainHover.hovered && sb.mainTip !== ""
        ToolTip.text: sb.mainTip
        ToolTip.delay: 700
    }

    // The hairline between the panes.
    Rectangle {
        visible: sb.showMenu
        x: menuPane.x - 0.5
        y: 4
        width: 1
        height: sb.height - 8
        color: sb.frame
    }

    Item {
        id: menuPane
        visible: sb.showMenu
        x: sb.width - width; y: 0
        width: 15
        height: sb.height
        PaneFill {
            leftSide: false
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
