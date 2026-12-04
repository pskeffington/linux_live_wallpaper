import QtQuick
import QtTest
import "../data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/url-utils.js" as UrlUtils

TestCase {
    name: "PlasmaWallpaperUrlUtils"

    function test_expandsEveryScreenPlaceholder() {
        compare(
            UrlUtils.withScreenDimensions(
                "https://example.invalid/[[screenWidth]]x[[screenHeight]]?size=[[screenWidth]]",
                1920,
                1080
            ),
            "https://example.invalid/1920x1080?size=1920"
        )
    }

    function test_preservesUrlsWithoutPlaceholders() {
        compare(
            UrlUtils.withScreenDimensions("https://example.invalid/map", 1920, 1080),
            "https://example.invalid/map"
        )
    }
}
