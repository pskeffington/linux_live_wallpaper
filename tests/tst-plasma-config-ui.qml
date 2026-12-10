import QtQuick
import QtTest

TestCase {
    name: "PlasmaWallpaperConfigUi"

    function test_acceptsPlasmaInjectedProperties() {
        const component = Qt.createComponent(
            "../data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/config.qml"
        )
        verify(component.status === Component.Ready, component.errorString())

        const configDialog = ({ currentWallpaper: "io.github.pskeffington.linux-live-wallpaper-webengine" })
        const wallpaperConfiguration = ({ Url: "https://example.invalid/" })
        const configUi = component.createObject(this, {
            "configDialog": configDialog,
            "wallpaperConfiguration": wallpaperConfiguration,
            "cfg_Url": wallpaperConfiguration.Url
        })
        verify(configUi !== null, component.errorString())
        compare(configUi.configDialog, configDialog)
        compare(configUi.wallpaperConfiguration, wallpaperConfiguration)
        compare(configUi.cfg_Url, wallpaperConfiguration.Url)
        configUi.destroy()
    }
}
