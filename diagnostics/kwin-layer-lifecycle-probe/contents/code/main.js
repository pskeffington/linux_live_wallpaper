/*
 * Read-only diagnostic probe. It never changes windows or desktop settings.
 * Enable temporarily while reproducing wallpaper start, hide, resume, and quit.
 */
(function () {
    "use strict";

    var targetAppId = "io.github.pskeffington.LinuxLiveWallpaper";

    function safeRead(window, property) {
        try {
            var value = window[property];
            return value === undefined || value === null ? null : value;
        } catch (_error) {
            return null;
        }
    }

    function isTarget(window) {
        var candidates = [
            safeRead(window, "desktopFileName"),
            safeRead(window, "resourceClass"),
            safeRead(window, "resourceName")
        ];
        return candidates.indexOf(targetAppId) !== -1;
    }

    function describe(window, eventName) {
        if (!isTarget(window)) {
            return;
        }

        var output = safeRead(window, "output");
        print("linux-live-wallpaper-probe", JSON.stringify({
            event: eventName,
            desktopFileName: safeRead(window, "desktopFileName"),
            resourceClass: safeRead(window, "resourceClass"),
            resourceName: safeRead(window, "resourceName"),
            outputName: output ? safeRead(output, "name") : null,
            outputGeometry: output ? safeRead(output, "geometry") : null,
            isHidden: safeRead(window, "hidden"),
            isShown: safeRead(window, "shown"),
            isOnAllDesktops: safeRead(window, "onAllDesktops")
        }));
    }

    workspace.stackingOrder.forEach(function (window) {
        describe(window, "existing");
    });

    workspace.windowAdded.connect(function (window) {
        describe(window, "added");
    });
    workspace.windowRemoved.connect(function (window) {
        describe(window, "removed");
    });
    workspace.windowShown.connect(function (window) {
        describe(window, "shown");
    });
    workspace.windowHidden.connect(function (window) {
        describe(window, "hidden");
    });
    workspace.screensChanged.connect(function () {
        print("linux-live-wallpaper-probe", JSON.stringify({
            event: "screensChanged",
            outputs: workspace.screens.map(function (screen) {
                return {
                    name: safeRead(screen, "name"),
                    geometry: safeRead(screen, "geometry")
                };
            })
        }));
    });

    print("linux-live-wallpaper-probe", "ready");
}());
