# HexaHub

The start of all Hexa apps for Windows: one window with a tile for each app, HexaAI, and the files used last.

- **Start:** click a tile. Type in the search field (Ctrl+F) and press Enter to start the first match.
- **Calculate:** type `12*3` or `200 + 10%` in the search field. Enter copies the result.
- **Note:** the menu shows a place for short notes. Right-click a tile to hide it.
- **Files:** recent files of the apps from Documents, Desktop, Downloads, Pictures, Music and Videos. Click one to open it,
  right-click it to pin it to the top, or drop any file on the window. Files that belong to no app open in HexaView.
- **Versions:** HexaHub uses the newest version it finds, installed or in the `Releases` folder. Right-click a tile to
  open the files last used with that app, install or update it, open its website or show its folder.
- **HexaAI** has no window of its own. HexaHub starts it in the background and opens it in the browser once it is ready.
  It stops when HexaHub closes, or with *Stop* in the menu of its tile.

HexaHub finds the `Releases` folder by itself when it is started from there. Otherwise choose the folder in the menu.

## Build and test

    cargo run --release
    cargo test
    cargo test --test real -- --ignored     (starts the real HexaAI for a moment; it must not be running)

## Phones

On Android, the app shows the other Hexa apps and starts them, or opens their websites. It has no website of its own.

## Licence

HexaHub is free and open source under the [BSD Zero Clause License](LICENSE): use it, change it, share it or sell it, for any
purpose. Naming the author is welcome, but not needed. Libraries and fonts by other people keep their own licences, which are
in [THIRD-PARTY.txt](THIRD-PARTY.txt); pass that file on with the app.
