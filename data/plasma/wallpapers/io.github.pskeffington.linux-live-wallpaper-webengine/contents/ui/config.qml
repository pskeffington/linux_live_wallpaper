import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.FormLayout {
    id: root

    // Plasma injects these into every wallpaper settings page. Declaring them
    // avoids runtime assignment errors in Plasma 6.8's dynamic config loader.
    property var configDialog
    property var wallpaperConfiguration
    property string cfg_Url

    signal configurationChanged()

    TextField {
        id: urlField
        Kirigami.FormData.label: "Website:"
        placeholderText: "https://example.com"
        text: root.cfg_Url
        onTextEdited: {
            root.cfg_Url = text
            root.configurationChanged()
        }
        Layout.fillWidth: true
    }
}
