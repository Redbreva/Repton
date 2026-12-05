// The BBC Micro SN76489 sound chip and the MOS SOUND / ENVELOPE commands, ticking at 100 Hz, with
// the Hi-Res soundscape swapped in when Hi-Res is on. The game sends SoundEvents; the app's audio
// thread turns them into samples. From src/audio.rs (v1.0).

import Foundation

private let MASTER: Float = 0.20

private let VOL_TABLE: [Float] = [
    0.0,
    MASTER * 0.039810717,
    MASTER * 0.050118723,
    MASTER * 0.06309573,
    MASTER * 0.07943282,
    MASTER * 0.1,
    MASTER * 0.12589253,
    MASTER * 0.15848932,
    MASTER * 0.19952624,
    MASTER * 0.25118864,
    MASTER * 0.31622776,
    MASTER * 0.39810717,
    MASTER * 0.5011872,
    MASTER * 0.63095737,
    MASTER * 0.7943282,
    MASTER,
]

private let DIVIDER_LUT: [Double] = (0 ..< 256).map { p in
    let freq = 261.626 * pow(2.0, (Double(p) - 53.0) / 48.0)
    return min(max((4_000_000.0 / (32.0 * freq)).rounded(), 1.0), 1023.0)
}

@inline(__always) private func pitchDivider(_ pitch: UInt8) -> Double { DIVIDER_LUT[Int(pitch)] }
@inline(__always) private func signedByte(_ v: UInt8) -> Int { Int(Int8(bitPattern: v)) }

public enum SoundEvent: Equatable {
    case sound(channel: UInt16, amplitude: Int16, pitch: UInt8, duration: UInt8)
    case envelope([UInt8])
    case flush(Int)
    case flushAll
    case tick
}

/// Where the games send their sounds: the app's audio output, or the trace log.
public protocol SoundSink: AnyObject {
    func push(_ ev: SoundEvent)
    func setHires(_ enabled: Bool)
}

extension SoundSink {
    public func sound(_ channel: UInt16, _ amplitude: Int16, _ pitch: UInt8, _ duration: UInt8) {
        push(.sound(channel: channel, amplitude: amplitude, pitch: pitch, duration: duration))
    }

    public func flushAll() { push(.flushAll) }
}

private struct Channel {
    var queue: [(Int, UInt8, UInt8)] = []
    var playing = false
    var level = 0
    var pitch: UInt8 = 0
    var ticksLeft = 0
    var env: [UInt8]?
    var envAmp = 0
    var envPhase: UInt8 = 0
    var envWait: UInt8 = 0
    var envSection = 0
    var envSteps: UInt8 = 0
    var basePitch: UInt8 = 0
    var phase: Double = 0
    var lfsr: UInt16 = 0x4000
    var noiseBit = true
}

public final class BbcSoundState {
    private var ch = [Channel](repeating: Channel(), count: 4)
    private var envelopes: [UInt8: [UInt8]] = [:]
    private var tickAcc: Double = 0
    private var hires = false
    private let warm: WarmSoundscape

    public init(sampleRate: Int = 48_000) {
        warm = WarmSoundscape(sampleRate: sampleRate)
        envelope(ENVELOPE_1)
    }

    public func setHires(_ enabled: Bool) {
        if hires == enabled { return }
        hires = enabled
        for n in 0 ..< 4 { flush(n) }
        warm.hardReset()
    }

    public func handleEvent(_ ev: SoundEvent) {
        if hires || ev == .flushAll { warm.handleEvent(ev) }
        switch ev {
        case let .sound(channel, amplitude, pitch, duration): sound(channel, amplitude, pitch, duration)
        case let .envelope(p): envelope(p)
        case let .flush(n): flush(n)
        case .flushAll: for n in 0 ..< 4 { flush(n) }
        case .tick: tick()
        }
    }

    private func envelope(_ p: [UInt8]) {
        envelopes[p[0]] = Array(p[1 ..< 14])
    }

    private func sound(_ chanWord: UInt16, _ amplitude: Int16, _ pitch: UInt8, _ duration: UInt8) {
        let n = Int(chanWord & 3)
        let amp = Int(amplitude)
        if chanWord & 0x10 != 0 {
            ch[n].queue.removeAll()
            ch[n].playing = false
        }
        if ch[n].queue.count < 5 { ch[n].queue.append((amp, pitch, duration)) }
        if !ch[n].playing { next(n) }
    }

    private func flush(_ n: Int) {
        if n < 4 {
            ch[n].queue.removeAll()
            ch[n].playing = false
            ch[n].level = 0
        }
    }

    private func next(_ n: Int) {
        guard !ch[n].queue.isEmpty else { return }
        let (amp, pitch, duration) = ch[n].queue.removeFirst()
        let env = amp > 0 ? envelopes[UInt8(truncatingIfNeeded: amp)] : nil
        ch[n].playing = true
        ch[n].pitch = pitch
        ch[n].basePitch = pitch
        ch[n].ticksLeft = duration == 255 ? -1 : Int(duration) * 5
        if let e = env {
            ch[n].env = e
            ch[n].envAmp = 0
            ch[n].envPhase = 0
            ch[n].envWait = 0
            ch[n].envSection = 0
            ch[n].envSteps = 0
            ch[n].level = 0
        } else {
            ch[n].env = nil
            ch[n].level = min(max(-amp, 0), 15)
        }
    }

    private func tick() {
        for n in 0 ..< 4 {
            if !ch[n].playing { continue }
            if ch[n].env != nil { Self.envelopeStep(&ch[n]) }
            if ch[n].ticksLeft > 0 {
                ch[n].ticksLeft -= 1
                if ch[n].ticksLeft == 0 {
                    if !ch[n].queue.isEmpty {
                        next(n)
                    } else if ch[n].env != nil {
                        ch[n].envPhase = 3
                        ch[n].ticksLeft = -2
                    } else {
                        ch[n].playing = false
                        ch[n].level = 0
                    }
                }
            } else if ch[n].ticksLeft == -2 && ch[n].envAmp <= 0 {
                ch[n].playing = false
                ch[n].level = 0
            }
        }
    }

    private static func envelopeStep(_ c: inout Channel) {
        guard let e = c.env else { return }
        let stepLen = max(e[0] & 0x7F, 1)
        c.envWait &+= 1
        if c.envWait < stepLen { return }
        c.envWait = 0
        if c.envSection < 3 {
            c.pitch = UInt8(truncatingIfNeeded: Int(c.pitch) + signedByte(e[1 + c.envSection]))
            c.envSteps &+= 1
            while c.envSection < 3 && c.envSteps >= e[4 + c.envSection] {
                c.envSection += 1
                c.envSteps = 0
            }
            if c.envSection == 3 && e[0] & 0x80 == 0 {
                c.envSection = 0
                c.pitch = c.basePitch
                while c.envSection < 3 && e[4 + c.envSection] == 0 { c.envSection += 1 }
            }
        }
        let aa = signedByte(e[7]), ad = signedByte(e[8]), as_ = signedByte(e[9]), ar = signedByte(e[10])
        let ala = Int(e[11]), ald = Int(e[12])
        switch c.envPhase {
        case 0:
            c.envAmp += aa
            if (aa > 0 && c.envAmp >= ala) || (aa <= 0 && c.envAmp <= ala) {
                c.envAmp = ala
                c.envPhase = 1
            }
        case 1:
            c.envAmp += ad
            if (ad < 0 && c.envAmp <= ald) || (ad > 0 && c.envAmp >= ald) || ad == 0 {
                if ad != 0 { c.envAmp = ald }
                c.envPhase = 2
            }
        case 2: c.envAmp += as_
        default: c.envAmp += ar
        }
        c.envAmp = min(max(c.envAmp, 0), 126)
        c.level = c.envAmp >> 3
    }

    private func nextSample(_ sampleRate: Double) -> Float {
        tickAcc += 100.0 / sampleRate
        while tickAcc >= 1.0 {
            tickAcc -= 1.0
            tick()
        }
        var mix: Float = 0
        let ch1Pitch = ch[1].pitch
        for n in 0 ..< 4 {
            if !ch[n].playing || ch[n].level <= 0 { continue }
            let isMusic = n > 0 && !(n == 3 && ch[n].basePitch == 200)
            let roleScale: Float = isMusic ? 0.5 : 1.0
            let vol = VOL_TABLE[min(max(ch[n].level, 0), 15)] * roleScale
            let wave: Float
            if n == 0 {
                let rate = ch[n].pitch & 3
                let white = ch[n].pitch & 4 != 0
                if rate == 3 && !white {
                    let d = pitchDivider(ch1Pitch)
                    let freq = 4_000_000.0 / (32.0 * d) / 15.0
                    ch[n].phase = (ch[n].phase + freq / sampleRate).truncatingRemainder(dividingBy: 1.0)
                    wave = ch[n].phase < (1.0 / 15.0) ? 1.0 : -1.0
                } else {
                    let shiftHz = rate == 3 ? 4_000_000.0 / (32.0 * pitchDivider(ch1Pitch))
                        : 4_000_000.0 / 512.0 / Double(UInt32(1) << rate)
                    ch[n].phase += shiftHz / sampleRate
                    while ch[n].phase >= 1.0 {
                        ch[n].phase -= 1.0
                        let l = ch[n].lfsr
                        let bit = l & 1
                        ch[n].noiseBit = bit != 0
                        let fb = white ? (l ^ (l >> 1)) & 1 : bit
                        ch[n].lfsr = (l >> 1) | (fb << 14)
                    }
                    wave = ch[n].noiseBit ? 1.0 : -1.0
                }
            } else {
                let d = pitchDivider(ch[n].pitch)
                let freq = 4_000_000.0 / (32.0 * d)
                ch[n].phase = (ch[n].phase + freq / sampleRate).truncatingRemainder(dividingBy: 1.0)
                wave = ch[n].phase < 0.5 ? 1.0 : -1.0
            }
            mix += wave * vol
        }
        return min(max(mix, -1.0), 1.0)
    }

    public func nextStereoSample(_ sampleRate: Double) -> (Float, Float) {
        if hires { return warm.nextStereoSample(sampleRate) }
        let s = nextSample(sampleRate)
        return (s, s)
    }
}
