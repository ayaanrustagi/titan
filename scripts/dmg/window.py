"""Gives the window of a mounted Titan image its look. Usage: window.py <mount point> <volume name>

Finder keeps the look of a window in a file called .DS_Store. It is written here directly, so that packaging
needs neither Finder nor a window on the screen.
"""
import sys
from pathlib import Path

import dsstore
import links

# Points. The picture is background.py's, which imports these.
WIDTH, HEIGHT = 660, 440
TITLE_BAR = 32
ICON, TEXT = 128, 13
# Finder reserves up to 122 points below the middle of an icon. People who have switched on the path bar and the status
# bar see 56 points less of the window. With this height it still does not scroll for them.
TITAN, APPLICATIONS = (160, 256), (500, 256)
# Only seen by people who show hidden files. Below the window they do not lie on the picture.
HIDDEN = {".background": (160, 700), ".VolumeIcon.icns": (500, 700)}


def look(background):
    # macOS 27 shows the path bar to those who have switched it on for all windows, whatever is written here.
    bars = ("Pathbar", "Sidebar", "StatusBar", "TabView", "Toolbar")
    window = {
        **{f"Show{bar}": False for bar in bars},
        "ContainerShowSidebar": False,
        "PreviewPaneVisibility": False,
        "SidebarWidth": 180,
        "WindowBounds": f"{{{{400, 300}}, {{{WIDTH}, {HEIGHT + TITLE_BAR}}}}}",
    }
    icons = {
        "viewOptionsVersion": 1,
        "backgroundType": 2,
        "backgroundImageAlias": links.alias(background),
        # The night, for as long as the picture is not there.
        **{f"backgroundColor{name}": value / 255 for name, value in (("Red", 9), ("Green", 9), ("Blue", 10))},
        "arrangeBy": "none",
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "gridSpacing": 100.0,
        "iconSize": float(ICON),
        "textSize": float(TEXT),
        "labelOnBottom": True,
        "showIconPreview": True,
        "showItemInfo": False,
        "scrollPositionX": 0.0,
        "scrollPositionY": 0.0,
    }
    places = {"Titan.app": TITAN, "Applications": APPLICATIONS, **HIDDEN}
    return {
        (".", b"bwsp"): dsstore.plist(window),
        (".", b"icvp"): dsstore.plist(icons),
        (".", b"pBBk"): dsstore.blob(links.bookmark(background)),
        # Icons, also for people who prefer lists. Finder has used both codes.
        (".", b"icvl"): dsstore.kind(b"icnv"),
        (".", b"vstl"): dsstore.kind(b"icnv"),
        (".", b"vSrn"): dsstore.long(1),
        **{(name, b"Iloc"): dsstore.place(*spot) for name, spot in places.items()},
    }


def main():
    mount, volume = Path(sys.argv[1]).resolve(), sys.argv[2]
    background = links.Target(mount, mount / ".background/background.tiff", volume)
    (mount / ".DS_Store").write_bytes(dsstore.dump(look(background)))


if __name__ == "__main__":
    main()
