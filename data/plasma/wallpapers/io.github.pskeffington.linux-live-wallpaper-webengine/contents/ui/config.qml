import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.FormLayout {
    id: root

    property string cfg_Url

    TextField {
        id: urlField
        Kirigami.FormData.label: "Website:"
        placeholderText: "https://example.com"
        text: root.cfg_Url
        onTextEdited: root.cfg_Url = text
        Layout.fillWidth: true
    }
}
