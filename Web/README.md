# Repton on the web

The Mac app **Repton**, running in a browser: *Repton*, and *Repton 3* with all its screen sets, both pictures and sound sets, the map,
the passwords, and keys or controller. **Repton Two** has a page of its own, made in [../WebTwo](../WebTwo/README.md). The rules, screens, drawing
and sound are the Mac games' own source, compiled to WebAssembly and drawn on a 2D canvas. The download is about 5.7 MB.

```zsh
./web.sh build                      # puts the site in ~/Developer/Builds/Repton-Web/site
./web.sh serve                      # plays it on this Mac
./web.sh test <pictures folder>     # plays it in a hidden, silent copy of Chrome
```

The tools and the page are shared by all the games and are in [BBCGameKit](https://github.com/Redbreva/BBCGameKit/tree/main/Web),
which must be cloned to `~/Developer/BBCGameKit` first. Its README says what else is needed, how to put the site on a web server, and
how the web version differs from the Mac's.

| File | What |
|---|---|
| `game.sh` | The game's name, files, lettering and port, for the shared tools, and which parts of the app to use |
| `look.js` | How the sound is played |
| `Join.swift` | Joins either game to the page: what the app's window does on the Mac, and what the tests ask |
| `test.mjs` | What the shared test needs to know about the game |

Three things are different here. The game goes to its status page when the page loses the keyboard. `1` to `0`, `-` and `=` do the same as
`F1` to `F12`, for keyboards and browsers that keep those for themselves, except while you type a password. And you can't add
Repton 3 packs of your own, which the Mac app reads from a folder.

The Hi-Res picture is two million dots, so the program draws several at a time (`SIMD` in `game.sh`). That needs Safari 16.4, Chrome 91,
Edge 91, Firefox 89 or later.

`Join.swift` can also run the key scripts of the Mac's trace tool in the browser (`test_script`). In every script, each frame's state, BBC
picture and BBC sound came out the same as on the Mac.
