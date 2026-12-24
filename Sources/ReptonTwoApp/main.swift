// Repton Two for macOS.

import ReptonCore
import ReptonShell

Shell.run(ShellConfig(title: "Repton Two", oldSaveFolder: "BBC Repton 2", newSaveFolder: "Repton Two")) { audio, pad, host in
    ReptonTwoDriver(audio: audio, pad: pad, host: host, pixarDiorama: true)
}
