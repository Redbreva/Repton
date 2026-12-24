#!/bin/zsh
# Renders the README gallery from the proof scripts in Tests/TraceScripts with repton-trace (built by
# run_tests.sh or `swift build -c release --scratch-path ~/Developer/Builds/Repton/.build`): each
# picture is the frame the script has reached at that point. Every run gets an empty HOME (plus the
# script's .home save, if it has one), so no real saves are read or written.
set -euo pipefail
cd "$(dirname "$0")/.."
TRACE="${REPTON_BUILD_DIR:-$HOME/Developer/Builds/Repton}/.build/release/repton-trace"
shots() {   # game script frames frame:name ...
    local game=$1 name=$2 frames=$3; shift 3
    local home=$(mktemp -d) folder=Repton
    [[ $game == repton2 ]] && folder="Repton Two"
    if [[ -d Tests/TraceScripts/$name.home ]]; then
        mkdir -p "$home/Library/Application Support"
        cp -R "Tests/TraceScripts/$name.home" "$home/Library/Application Support/$folder"
    fi
    local args=(--pixar) s
    for s in "$@"; do args+=(--png "${s%%:*}:docs/${s#*:}.png"); done
    HOME=$home "$TRACE" $game "Tests/TraceScripts/$name.txt" $frames assets $args >/dev/null
    rm -rf "$home"
    # The pictures are written at twice the window's 1024 x 832
    for s in "$@"; do sips -z 832 1024 "docs/${s#*:}.png" >/dev/null; done
}
fronts() {  # game title_hires title_bbc: the title page, with an empty HOME so the scores are the game's own
    local home=$(mktemp -d) pre=""
    [[ $1 == repton2 ]] && pre=r2_
    HOME=$home "$TRACE" --front $1 "$home" >/dev/null
    cp "$home/${pre}title_hires.png" "docs/$2.png"
    cp "$home/${pre}title_bbc.png" "docs/$3.png"
    rm -rf "$home"
    sips -z 832 1024 "docs/$2.png" "docs/$3.png" >/dev/null
}
fronts repton  00_hires_title    00_bbc_title
fronts repton2 00_r2_hires_title 00_r2_bbc_title
shots repton  smoke    1200 100:01_bbc_status 500:02_bbc_repton1 650:03_bbc_map 1150:04_hires_status
shots repton  walk_r3  7000 600:05_hires_prelude 6000:06_hires_level_select 6600:07_hires_toccata 6900:08_hires_map
shots repton  ui       200  150:09_bbc_passwords
shots repton  custom   4000 3900:10_hires_finished
shots repton2 r2_ui    2200 75:11_r2_bbc_status 300:12_r2_bbc_finished 975:13_r2_bbc_map 1800:14_r2_hires_playing 1950:15_r2_hires_map 2175:16_r2_hires_status
shots repton2 r2_walk_a 1000 900:17_r2_bbc_playing
