// Repton (Repton 1 and the Repton 3 packs) for macOS.

import ReptonCore
import ReptonShell

Shell.run(ShellConfig(title: "Repton", oldSaveFolder: "BBC Repton", newSaveFolder: "Repton")) { audio, host in
    ReptonDriver(audio: audio, host: host, pixarDiorama: true)
}
