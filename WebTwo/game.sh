# What BBCGameKit/Web/web.sh needs to know about this game: as for Repton, but for these.
source "$GAME/Web/game.sh"
NAME='Repton Two'
FILES=(assets/repton2 assets/screens/repton2_title.png ${(M)FILES:#*sprites*})
PICTURES=(assets/screens/repton2_title.png)
PORT=8142                     # where ./web.sh serve puts it on this Mac
DRIVER='ReptonTwoDriver(audio: audio, pad: pad, host: host, pixarDiorama: true)'
JOIN="$GAME/Web/Join.swift"   # the same one
