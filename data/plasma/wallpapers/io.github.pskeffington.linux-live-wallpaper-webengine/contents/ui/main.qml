pragma ComponentBehavior: Bound

import QtQuick
import QtWebEngine
import org.kde.plasma.plasmoid
import "url-utils.js" as UrlUtils

WallpaperItem {
    id: root

    property string startupError: ""
    property bool pageLoading: false
    property var webView: null
    property int webViewGeneration: 0
    property string activeSourceUrl: ""
    property string lastRequestedUrl: ""
    property var wallpaperConfiguration: root.configuration
    property string configuredUrl: root.wallpaperConfiguration.Url || ""
    property bool paused: Boolean(root.wallpaperConfiguration.Paused)
    property bool browsingMode: Boolean(root.wallpaperConfiguration.BrowsingMode)
    property bool openExternalLinks: root.wallpaperConfiguration.OpenExternalLinks !== false
    property var allowedTlsHosts: []
    property bool tlsHostsLoaded: true
    property string lastCommandToken: ""
    property string lastSettingsToken: ""
    property string pageSettingsUrl: ""
    property bool pageSettingsLoaded: Boolean(root.wallpaperConfiguration.TransportInitialized)
    property real pageZoom: 1.0
    property real pageOpacity: 1.0
    property double pageReloadSeconds: 0
    property double pageReloadElapsed: 0
    property bool muteAudio: true
    property bool invertColors: false
    property bool transparentBackground: false
    property string pageUserAgent: ""
    property string pageCss: ""
    property string pageJavaScript: ""

    function isSupportedUrl(address) {
        const candidate = address.trim().toLowerCase()
        return candidate.startsWith("http://")
            || candidate.startsWith("https://")
            || candidate.startsWith("file:///")
            || candidate.startsWith("file://localhost/")
    }

    function normalizedTlsHost(host) {
        let canonical = String(host).trim().toLowerCase()
        if (canonical.endsWith(".")) {
            canonical = canonical.slice(0, -1)
        }
        return canonical
    }

    function normalizedLocalPageUrl(address) {
        let normalized = String(Qt.resolvedUrl(address)).split("#")[0]
        const localhostPrefix = "file://localhost/"
        if (normalized.toLowerCase().startsWith(localhostPrefix)) {
            normalized = "file:///" + normalized.slice(localhostPrefix.length)
        }
        return normalized
    }

    function currentUrl() {
        let address = ""
        if (isSupportedUrl(configuredUrl)) {
            address = configuredUrl.trim()
        } else if (isSupportedUrl(activeSourceUrl)) {
            address = activeSourceUrl.trim()
        } else {
            return "about:blank"
        }
        const screenWidth = Math.round(root.width * Screen.devicePixelRatio)
        const screenHeight = Math.round(root.height * Screen.devicePixelRatio)
        return UrlUtils.withScreenDimensions(address, screenWidth, screenHeight)
    }

    function syncWebViewUrl() {
        if (!root.webView) {
            return
        }
        const nextUrl = pageSettingsLoaded && tlsHostsLoaded
            ? currentUrl() : "about:blank"
        if (nextUrl === lastRequestedUrl) {
            return
        }
        lastRequestedUrl = nextUrl
        root.webView.url = nextUrl
    }

    function initializeWebView() {
        if (root.paused || !root.webView) {
            return
        }
        // Create a fresh WebEngine item on resume to replace a stale surface.
        // Restore the saved page settings before navigating to the source.
        root.applyPageSettings()
        const nextUrl = root.pageSettingsLoaded && root.tlsHostsLoaded
            ? root.currentUrl() : "about:blank"
        if (root.webView.url.toString() === nextUrl) {
            root.lastRequestedUrl = nextUrl
            return
        }
        root.lastRequestedUrl = ""
        root.pageLoading = true
        root.startupError = ""
        root.syncWebViewUrl()
    }

    Component.onCompleted: {
        console.info("Linux Live Wallpaper WebEngine QML: qml-r5; recreate surface on resume")
        activeSource.reloadCommand()
        activeSource.reloadPageSettings()
        syncWebViewUrl()
    }

    // WallpaperItem itself does not guarantee an opaque scenegraph surface.
    // Paint the configured fallback before WebEngine so a not-yet-rendered or
    // transparent page cannot expose an uninitialized wallpaper surface.
    Rectangle {
        anchors.fill: parent
        color: root.paused ? "#000000"
            : root.transparentBackground ? "transparent" : "#15191f"
    }

    Rectangle {
        anchors.fill: parent
        color: "#000000"
        visible: root.paused
        z: 2
    }

    onConfiguredUrlChanged: {
        pageSettingsLoaded = false
        pageReloadElapsed = 0
        activeSource.reloadPageSettings()
        syncWebViewUrl()
    }

    onActiveSourceUrlChanged: syncWebViewUrl()
    onPageSettingsLoadedChanged: syncWebViewUrl()
    onTlsHostsLoadedChanged: syncWebViewUrl()
    onWidthChanged: syncWebViewUrl()
    onHeightChanged: syncWebViewUrl()

    function decodeHex(encoded) {
        if (!encoded || encoded === "-") {
            return ""
        }
        if (encoded.length % 2 !== 0 || !/^[0-9a-f]+$/i.test(encoded)) {
            return ""
        }
        let escaped = ""
        for (let index = 0; index < encoded.length; index += 2) {
            escaped += "%" + encoded.slice(index, index + 2)
        }
        try {
            return decodeURIComponent(escaped)
        } catch (_error) {
            return ""
        }
    }

    function resetPageSettings() {
        pageZoom = 1.0
        pageOpacity = 1.0
        pageReloadSeconds = 0
        muteAudio = true
        invertColors = false
        transparentBackground = false
        pageUserAgent = ""
        pageCss = ""
        pageJavaScript = ""
    }

    function applyPageSettings() {
        if (!root.webView) {
            return
        }
        root.webView.zoomFactor = pageZoom
        root.webView.opacity = pageOpacity
        root.webView.audioMuted = muteAudio
        root.webView.backgroundColor = transparentBackground ? "transparent" : "#15191f"
        updatePageScripts()
        if (root.webView.profile) {
            root.webView.profile.httpUserAgent = pageUserAgent
        }
    }

    function updatePageScripts() {
        const scripts = []
        if (pageJavaScript.length > 0) {
            const script = WebEngine.script()
            script.name = "linux-live-wallpaper-custom-javascript"
            script.injectionPoint = WebEngineScript.DocumentCreation
            script.worldId = WebEngineScript.MainWorld
            script.runsOnSubFrames = false
            script.sourceCode = pageJavaScript
            scripts.push(script)
        }

        const baseCss = "html:has(body > img:only-child), html:has(body > img:only-child) body { width: 100%; height: 100%; margin: 0; padding: 0; overflow: hidden; } html:has(body > img:only-child) body > img:only-child { display: block !important; width: 100vw !important; height: 100vh !important; object-fit: cover !important; }\n"
        const invertCss = invertColors
            ? "html { filter: invert(1) hue-rotate(180deg) !important; } img, video, canvas, picture, svg image { filter: invert(1) hue-rotate(180deg) !important; }\n"
            : ""
        const serializedCss = JSON.stringify(baseCss + invertCss + pageCss)
        const browsing = root.browsingMode ? "true" : "false"
        const styleScript = WebEngine.script()
        styleScript.name = "linux-live-wallpaper-page-styles"
        styleScript.injectionPoint = WebEngineScript.DocumentReady
        styleScript.worldId = WebEngineScript.MainWorld
        styleScript.runsOnSubFrames = false
        styleScript.sourceCode = "(()=>{const css=" + serializedCss
            + ";const element=document.documentElement;if(!element)return;let style=document.getElementById('linux-live-wallpaper-custom-style');if(!style){style=document.createElement('style');style.id='linux-live-wallpaper-custom-style';element.appendChild(style)}style.textContent=css;element.classList.add('is-plash-app');element.classList.toggle('plash-is-browsing-mode',"
            + browsing + ");})();"
        scripts.push(styleScript)
        if (root.webView) {
            root.webView.userScripts.collection = scripts
        }
    }

    function updatePageClasses() {
        const browsing = root.browsingMode ? "true" : "false"
        if (!root.webView) {
            return
        }
        root.webView.runJavaScript("document.documentElement?.classList.add('is-plash-app');"
            + "document.documentElement?.classList.toggle('plash-is-browsing-mode', "
            + browsing + ");")
    }

    Connections {
        target: root.webView ? root.webView.profile : null
        function onDownloadRequested(download) {
            download.cancel()
        }
        function onPresentNotification(notification) {
            notification.close()
        }
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: {
            activeSource.reloadCommand()
            activeSource.reloadPageSettings()
            if (root.paused || root.pageReloadSeconds <= 0) {
                root.pageReloadElapsed = 0
            } else {
                root.pageReloadElapsed += 1
                if (root.pageReloadElapsed >= root.pageReloadSeconds) {
                    if (root.webView) {
                        root.webView.reload()
                    }
                    root.pageReloadElapsed = 0
                }
            }
        }
    }

    QtObject {
        id: activeSource

        function reloadCommand() {
            const value = String(root.wallpaperConfiguration.Command || "")
            const parts = value.split("\t")
            if (parts.length !== 3 || parts[0] !== "v1"
                    || parts[2] === root.lastCommandToken) {
                return
            }
            root.lastCommandToken = parts[2]
            if (parts[1] === "reload") {
                if (root.webView) {
                    root.webView.reload()
                }
            } else if (parts[1] === "back") {
                if (root.webView) {
                    root.webView.goBack()
                }
            } else if (parts[1] === "forward") {
                if (root.webView) {
                    root.webView.goForward()
                }
            }
        }

        function reloadPageSettings() {
            root.paused = Boolean(root.wallpaperConfiguration.Paused)
            root.browsingMode = Boolean(root.wallpaperConfiguration.BrowsingMode)
            root.openExternalLinks = root.wallpaperConfiguration.OpenExternalLinks !== false
            root.allowedTlsHosts = String(root.wallpaperConfiguration.AllowedTlsHosts || "")
                .split("\n")
                .map(host => root.normalizedTlsHost(host))
                .filter(host => host.length > 0)
            root.tlsHostsLoaded = true
            const value = String(root.wallpaperConfiguration.PageSettings || "").trim()
            if (!root.wallpaperConfiguration.TransportInitialized) {
                return
            }
            if (!value) {
                if (root.configuredUrl) {
                    root.resetPageSettings()
                    root.pageSettingsLoaded = true
                    root.applyPageSettings()
                }
                return
            }
            const fields = value.split("\t")
            if (fields.length !== 11 || fields[0] !== "v1") {
                return
            }
            const sourceUrl = root.decodeHex(fields[1])
            if (!root.isSupportedUrl(sourceUrl)) {
                return
            }
            if (root.configuredUrl && root.configuredUrl.trim() !== sourceUrl) {
                if (value !== root.lastSettingsToken || !root.pageSettingsLoaded) {
                    root.resetPageSettings()
                    root.pageSettingsLoaded = true
                    root.lastSettingsToken = value
                    root.applyPageSettings()
                }
                return
            }
            const zoom = Number(fields[2])
            const opacity = Number(fields[3])
            const reloadSeconds = Number(fields[10])
            if (!Number.isFinite(zoom) || zoom < 0.25 || zoom > 5.0
                    || !Number.isFinite(opacity) || opacity < 0.0 || opacity > 1.0
                    || !Number.isInteger(reloadSeconds) || reloadSeconds < 0
                    || !["0", "1"].includes(fields[4])
                    || !["0", "1"].includes(fields[5])
                    || !["0", "1"].includes(fields[6])) {
                return
            }
            if (value === root.lastSettingsToken) {
                root.pageSettingsLoaded = true
                return
            }
            root.lastSettingsToken = value
            root.pageSettingsUrl = sourceUrl
            if (!root.configuredUrl) {
                root.activeSourceUrl = sourceUrl
            }
            root.pageZoom = zoom
            root.pageOpacity = opacity
            root.pageReloadSeconds = reloadSeconds
            root.pageReloadElapsed = 0
            root.muteAudio = fields[4] === "1"
            root.invertColors = fields[5] === "1"
            root.transparentBackground = fields[6] === "1"
            root.pageUserAgent = root.decodeHex(fields[7])
            root.pageCss = root.decodeHex(fields[8])
            root.pageJavaScript = root.decodeHex(fields[9])
            root.pageSettingsLoaded = true
            root.applyPageSettings()
            if (root.webView && root.webView.url.toString() === root.currentUrl()) {
                root.webView.reload()
            }
        }
    }

    Loader {
        id: webViewLoader
        anchors.fill: parent
        z: 1
        active: !root.paused
        sourceComponent: webViewComponent
        onItemChanged: {
            root.webView = item
            root.webViewGeneration += 1
            const generation = root.webViewGeneration
            if (item) {
                Qt.callLater(function() {
                    if (generation === root.webViewGeneration) {
                        root.initializeWebView()
                    }
                })
            }
        }
    }

    Component {
        id: webViewComponent

        WebEngineView {
            id: webEngineView
            anchors.fill: parent
            backgroundColor: "#15191f"
            enabled: root.browsingMode
            settings.focusOnNavigationEnabled: root.browsingMode
            settings.localContentCanAccessRemoteUrls: false
            settings.localContentCanAccessFileUrls: false
            settings.javascriptCanOpenWindows: false
            settings.fullScreenSupportEnabled: false
            onNavigationRequested: function(request) {
                const address = request.url.toString()
                const candidate = address.toLowerCase()
                const isWeb = candidate.startsWith("http://") || candidate.startsWith("https://")
                if (isWeb && root.openExternalLinks
                        && request.navigationType === WebEngineNavigationRequest.LinkClickedNavigation) {
                    if (!Qt.openUrlExternally(address)) {
                        console.warn("Linux Live Wallpaper could not open external link:", address)
                    }
                    request.reject()
                    return
                }
                const isSameLocalPage = (candidate.startsWith("file:///")
                        || candidate.startsWith("file://localhost/"))
                    && root.normalizedLocalPageUrl(address)
                        === root.normalizedLocalPageUrl(root.currentUrl())
                if (isWeb || isSameLocalPage) {
                    request.accept()
                } else {
                    request.reject()
                }
            }
            onPermissionRequested: function(request) {
                request.deny()
            }
            onCertificateError: function(error) {
                const host = root.normalizedTlsHost(error.url.host)
                if (error.overridable
                        && error.type === WebEngineCertificateError.CertificateAuthorityInvalid
                        && root.allowedTlsHosts.includes(host)) {
                    error.acceptCertificate()
                } else {
                    error.rejectCertificate()
                }
            }
            onLoadingChanged: function(request) {
                if (request.status === WebEngineView.LoadStartedStatus) {
                    root.pageLoading = true
                    root.startupError = ""
                } else if (request.status === WebEngineView.LoadFailedStatus) {
                    root.pageLoading = false
                    root.startupError = request.errorString
                    console.warn("Linux Live Wallpaper WebEngine load failed:", request.errorString)
                } else if (request.status === WebEngineView.LoadSucceededStatus) {
                    root.pageLoading = false
                    root.startupError = ""
                    console.info("Linux Live Wallpaper WebEngine loaded:", webEngineView.url.toString())
                    root.updatePageClasses()
                }
            }
            onRenderProcessTerminated: function(terminationStatus, exitCode) {
                let reason = "unknown reason"
                if (terminationStatus === WebEngineView.AbnormalTerminationStatus) {
                    reason = "abnormal exit"
                } else if (terminationStatus === WebEngineView.CrashedTerminationStatus) {
                    reason = "crash"
                } else if (terminationStatus === WebEngineView.KilledTerminationStatus) {
                    reason = "process killed"
                }
                root.pageLoading = false
                root.startupError = "Embedded browser renderer stopped: " + reason
                    + " (exit code " + exitCode + ")."
                console.warn("Linux Live Wallpaper WebEngine renderer terminated:",
                    reason, "exit code", exitCode)
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        color: "#15191f"
        visible: !root.paused
            && (!root.pageSettingsLoaded || !root.tlsHostsLoaded
                || root.pageLoading || root.startupError.length > 0)
        z: 3

        Column {
            anchors.centerIn: parent
            width: Math.min(parent.width - 48, 480)
            spacing: 8

            Text {
                width: parent.width
                text: root.startupError.length > 0
                    ? "Live wallpaper page failed to load"
                    : "Loading live wallpaper…"
                color: "#f1f3f5"
                font.pixelSize: 18
                font.weight: Font.DemiBold
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
            }

            Text {
                width: parent.width
                text: root.startupError.length > 0
                    ? "Open Linux Live Wallpaper QA Companion for diagnostics."
                    : "Waiting for the page and controller settings."
                color: "#b8c0cc"
                font.pixelSize: 13
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
            }

            Text {
                width: parent.width
                visible: root.startupError.length > 0
                text: root.startupError
                color: "#f1b6b6"
                font.pixelSize: 12
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                maximumLineCount: 3
                elide: Text.ElideRight
            }
        }
    }
}
