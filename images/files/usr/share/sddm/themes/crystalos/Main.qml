// Ekran logowania w stylu CrystalDE: ciemny panel, akcent, Inter. Tylko QtQuick, bez dodatkowych modułów.
import QtQuick

Rectangle {
    id: root
    color: "#0b0d11"
    property int userIndex: Math.max(0, userModel.lastIndex)
    property int sessionIndex: Math.max(0, sessionModel.lastIndex)
    property string userName: ""
    property string realName: ""
    property string sessionName: ""
    readonly property string face: "Inter"

    function login() {
        message.text = ""
        sddm.login(userName, password.text, sessionIndex)
    }

    gradient: Gradient {
        GradientStop { position: 0; color: "#18202e" }
        GradientStop { position: 1; color: "#0b0d11" }
    }

    Repeater {
        model: userModel
        Item {
            readonly property bool current: index === root.userIndex
            onCurrentChanged: sync()
            Component.onCompleted: sync()
            function sync() {
                if (current) {
                    root.userName = model.name
                    root.realName = model.realName || model.name
                }
            }
        }
    }
    Repeater {
        model: sessionModel
        Item {
            readonly property bool current: index === root.sessionIndex
            onCurrentChanged: if (current) root.sessionName = model.name
            Component.onCompleted: if (current) root.sessionName = model.name
        }
    }

    // Formularz jest na każdym monitorze: Wayland nie mówi pewnie, który jest główny.
    Text {
        id: clock
        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height * 0.12
        color: "white"
        font { family: root.face; pixelSize: 72; weight: Font.DemiBold }
        function refresh() { text = Qt.formatTime(new Date(), "HH:mm") }
        Component.onCompleted: refresh()
        Timer { interval: 1000; running: true; repeat: true; onTriggered: clock.refresh() }
    }

    Rectangle {
        id: panel
        anchors.centerIn: parent
        width: 360
        height: content.height + 56
        radius: 22
        color: Qt.rgba(16 / 255, 18 / 255, 23 / 255, 0.86)
        border.color: Qt.rgba(1, 1, 1, 0.09)

        Column {
            id: content
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 28 }
            spacing: 14

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                text: root.realName
                color: "white"
                font { family: root.face; pixelSize: 22; weight: Font.DemiBold }
            }
            Text {
                visible: userModel.count > 1
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: "Zmień użytkownika"
                color: "#a9b0bd"
                font { family: root.face; pixelSize: 13 }
                MouseArea { anchors.fill: parent; onClicked: root.userIndex = (root.userIndex + 1) % userModel.count }
            }
            Rectangle {
                width: parent.width
                height: 42
                radius: 14
                color: Qt.rgba(1, 1, 1, 0.07)
                border.color: password.activeFocus ? "#3584e4" : Qt.rgba(1, 1, 1, 0.09)
                border.width: password.activeFocus ? 2 : 1
                TextInput {
                    id: password
                    anchors { fill: parent; leftMargin: 14; rightMargin: 14 }
                    verticalAlignment: TextInput.AlignVCenter
                    clip: true
                    focus: true
                    color: "white"
                    echoMode: TextInput.Password
                    font { family: root.face; pixelSize: 15 }
                    onAccepted: root.login()
                    Component.onCompleted: forceActiveFocus()
                }
                Text {
                    anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
                    visible: password.text === ""
                    text: "Hasło"
                    color: "#8b93a1"
                    font: password.font
                }
            }
            Rectangle {
                width: parent.width
                height: 42
                radius: 14
                color: loginArea.pressed ? "#2a6bbd" : "#3584e4"
                Text {
                    anchors.centerIn: parent
                    text: "Zaloguj"
                    color: "white"
                    font { family: root.face; pixelSize: 15; weight: Font.DemiBold }
                }
                MouseArea { id: loginArea; anchors.fill: parent; onClicked: root.login() }
            }
            Text {
                id: message
                visible: text !== ""
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                color: "#ff7b7b"
                font { family: root.face; pixelSize: 13 }
            }
            Text {
                visible: keyboard.capsLock
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: "Caps Lock jest włączony"
                color: "#f5c451"
                font { family: root.face; pixelSize: 13 }
            }
        }
    }

    Row {
        anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter; bottomMargin: 32 }
        spacing: 28
        Repeater {
            model: [
                { label: "Sesja: " + root.sessionName, action: "session", shown: sessionModel.rowCount() > 1 },
                { label: "Uśpij", action: "suspend", shown: sddm.canSuspend },
                { label: "Uruchom ponownie", action: "reboot", shown: sddm.canReboot },
                { label: "Wyłącz", action: "off", shown: sddm.canPowerOff }
            ]
            Text {
                visible: modelData.shown
                text: modelData.label
                color: area.containsMouse ? "white" : "#a9b0bd"
                font { family: root.face; pixelSize: 14 }
                MouseArea {
                    id: area
                    anchors { fill: parent; margins: -8 }
                    hoverEnabled: true
                    onClicked: {
                        if (modelData.action === "session") root.sessionIndex = (root.sessionIndex + 1) % sessionModel.rowCount()
                        else if (modelData.action === "suspend") sddm.suspend()
                        else if (modelData.action === "reboot") sddm.reboot()
                        else sddm.powerOff()
                    }
                }
            }
        }
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            password.text = ""
            message.text = "Złe hasło. Spróbuj jeszcze raz."
            password.forceActiveFocus()
        }
    }
}
