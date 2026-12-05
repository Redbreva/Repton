// The Hi-Res soundscape: a 28-voice stereo synthesiser that plays Repton's music and effects as warm
// instruments, with a damped reverb and soft saturation. From src/soundscape.rs (v1.0).

import Foundation

/// Rust's f32 TAU and FRAC_1_SQRT_2 (Swift's Float.pi is rounded down, so not 2 * .pi).
let TAU = Float(bitPattern: 0x40C9_0FDB)
let FRAC_1_SQRT_2 = Float(bitPattern: 0x3F35_04F3)

private let MAX_VOICES = 28

private enum VoiceKind { case bass, harmony, lead, diamondChime, rockThud, deathImpact, monsterCrush, timePulse }

private struct PolyVoice {
    var active = false
    var kind = VoiceKind.lead
    var age: Float = 0
    var total: Float = 0.76
    var freq: Float = 220
    var freqEnd: Float = 220
    var amp: Float = 0
    var lGain = FRAC_1_SQRT_2
    var rGain = FRAC_1_SQRT_2
    var attack: Float = 0.01
    var decay: Float = 0.2
    var sustain: Float = 0.3
    var hold: Float = 0.15
    var release: Float = 0.4
    var phase1: Float = 0, phase2: Float = 0, phase3: Float = 0
    var lpZ: Float = 0
    var lpCutoffStart: Float = 2000
    var lpCutoffEnd: Float = 600
    var lpEnv: Float = 1
    var lpMul: Float = 1
    var envA: Float = 1, mulA: Float = 1, envB: Float = 1, mulB: Float = 1
    var rng: UInt32 = 0x1234_5678

    mutating func initRates(_ pan: Float, _ dt: Float, _ rateA: Float, _ rateB: Float) {
        total = attack + decay + hold + release
        lGain = sqrtf(min(max((1.0 - pan) * 0.5, 0.0), 1.0))
        rGain = sqrtf(min(max((1.0 + pan) * 0.5, 0.0), 1.0))
        lpEnv = 1
        lpMul = expf(-8.0 * dt)
        envA = 1
        mulA = rateA > 0 ? expf(-rateA * dt) : 1
        envB = 1
        mulB = rateB > 0 ? expf(-rateB * dt) : 1
    }

    mutating func nextNoise() -> Float {
        var x = rng
        x ^= x << 13
        x ^= x >> 17
        x ^= x << 5
        rng = x
        return Float(x >> 8) / 8_388_608.0 - 1.0
    }

    func envelope() -> Float {
        let t = age
        if t < attack {
            return min(max(t / max(attack, 1e-4), 0.0), 1.0)
        } else if t < attack + decay {
            let u = (t - attack) / max(decay, 1e-4)
            return 1.0 + (sustain - 1.0) * u
        } else if t < attack + decay + hold {
            return sustain
        } else {
            let rt = t - (attack + decay + hold)
            if rt >= release { return 0 }
            let u = rt / max(release, 1e-4)
            let rem = 1.0 - u
            return sustain * rem * rem
        }
    }

    mutating func sample(_ dt: Float, _ sr: Float) -> (Float, Float) {
        if age >= total {
            active = false
            return (0, 0)
        }
        let env = envelope()
        age += dt
        let raw: Float
        switch kind {
        case .bass:
            let f = freq
            phase1 = (phase1 + f * dt).truncatingRemainder(dividingBy: 1.0)
            phase2 = (phase2 + (f * 1.003) * dt).truncatingRemainder(dividingBy: 1.0)
            phase3 = (phase3 + (f * 0.5) * dt).truncatingRemainder(dividingBy: 1.0)
            let s1 = sinf(phase1 * TAU)
            let tri = 4.0 * abs(phase2 - 0.5) - 1.0
            let sub = sinf(phase3 * TAU)
            raw = 0.55 * s1 + 0.30 * tri + 0.22 * sub
        case .harmony:
            let f = freq
            phase1 = (phase1 + (f * 0.9975) * dt).truncatingRemainder(dividingBy: 1.0)
            phase2 = (phase2 + (f * 1.0025) * dt).truncatingRemainder(dividingBy: 1.0)
            phase3 = (phase3 + (f * 2.0) * dt).truncatingRemainder(dividingBy: 1.0)
            let tri1 = 4.0 * abs(phase1 - 0.5) - 1.0
            let s2 = sinf(phase2 * TAU)
            let h2 = sinf(phase3 * TAU) * envA
            envA *= mulA
            raw = 0.48 * s2 + 0.40 * tri1 + 0.22 * h2
        case .lead:
            let vib = 1.0 + 0.0022 * sinf(age * 5.2 * TAU) * min(age * 3.0, 1.0)
            let f = freq * vib
            phase1 = (phase1 + f * dt).truncatingRemainder(dividingBy: 1.0)
            phase2 = (phase2 + (f * 2.0) * dt).truncatingRemainder(dividingBy: 1.0)
            phase3 = (phase3 + (f * 3.0) * dt).truncatingRemainder(dividingBy: 1.0)
            let s1 = sinf(phase1 * TAU)
            let s2 = sinf(phase2 * TAU) * (0.28 + 0.25 * envA)
            let s3 = sinf(phase3 * TAU) * (0.08 * envB)
            envA *= mulA
            envB *= mulB
            let warmTri = 4.0 * abs(phase1 - 0.5) - 1.0
            raw = 0.62 * s1 + 0.18 * warmTri + s2 + s3
        case .diamondChime:
            let f = freq
            phase1 = (phase1 + f * dt).truncatingRemainder(dividingBy: 1.0)
            phase2 = (phase2 + (f * 2.002) * dt).truncatingRemainder(dividingBy: 1.0)
            let s1 = sinf(phase1 * TAU)
            let s2 = sinf(phase2 * TAU) * envA
            envA *= mulA
            raw = 0.72 * s1 + 0.35 * s2
        case .rockThud:
            let pitchDrop = freqEnd + (freq - freqEnd) * envA
            phase1 = (phase1 + pitchDrop * dt).truncatingRemainder(dividingBy: 1.0)
            let thud = sinf(phase1 * TAU) * envB
            envA *= mulA
            envB *= mulB
            let n = nextNoise() * 0.45
            raw = 0.78 * thud + n
        case .deathImpact:
            let pitchDrop = freqEnd + (freq - freqEnd) * envA
            phase1 = (phase1 + pitchDrop * dt).truncatingRemainder(dividingBy: 1.0)
            envA *= mulA
            let boom = sinf(phase1 * TAU)
            let n = nextNoise() * 0.55
            raw = 0.65 * boom + n
        case .monsterCrush:
            let pitchDrop = freqEnd + (freq - freqEnd) * envA
            phase1 = (phase1 + pitchDrop * dt).truncatingRemainder(dividingBy: 1.0)
            let tri = 4.0 * abs(phase1 - 0.5) - 1.0
            let n = nextNoise() * 0.35 * envB
            envA *= mulA
            envB *= mulB
            raw = 0.75 * tri + n
        case .timePulse:
            let progress = min(max(age / max(total, 1e-4), 0.0), 1.0)
            let f = freq + (freqEnd - freq) * progress
            phase1 = (phase1 + f * dt).truncatingRemainder(dividingBy: 1.0)
            phase2 = (phase2 + (f * 1.5) * dt).truncatingRemainder(dividingBy: 1.0)
            raw = 0.75 * sinf(phase1 * TAU) + 0.25 * sinf(phase2 * TAU)
        }
        let cutoff = lpCutoffEnd + (lpCutoffStart - lpCutoffEnd) * lpEnv
        lpEnv *= lpMul
        let w = TAU * cutoff
        let alpha = min(max(w / (w + sr), 0.002), 0.99)
        lpZ += alpha * (raw - lpZ)
        let sig = lpZ * env * amp
        return (sig * lGain, sig * rGain)
    }
}

private struct WarmReverb {
    var combL: [[Float]], combR: [[Float]]
    var combIdxL = [0, 0, 0, 0], combIdxR = [0, 0, 0, 0]
    var combDampL: [Float] = [0, 0, 0, 0], combDampR: [Float] = [0, 0, 0, 0]
    var apL: [[Float]], apR: [[Float]]
    var apIdxL = [0, 0], apIdxR = [0, 0]

    init(sampleRate: Int) {
        let scale = max(Float(sampleRate) / 44_100.0, 0.5)
        func mk(_ base: Int) -> [Float] { [Float](repeating: 0, count: max(Int(Float(base) * scale), 32)) }
        combL = [mk(1116), mk(1188), mk(1277), mk(1356)]
        combR = [mk(1139), mk(1211), mk(1300), mk(1379)]
        apL = [mk(556), mk(441)]
        apR = [mk(579), mk(464)]
    }

    mutating func clear() {
        for i in 0 ..< 4 {
            combL[i] = [Float](repeating: 0, count: combL[i].count)
            combR[i] = [Float](repeating: 0, count: combR[i].count)
        }
        for i in 0 ..< 2 {
            apL[i] = [Float](repeating: 0, count: apL[i].count)
            apR[i] = [Float](repeating: 0, count: apR[i].count)
        }
        combDampL = [0, 0, 0, 0]
        combDampR = [0, 0, 0, 0]
    }

    mutating func process(_ inL: Float, _ inR: Float) -> (Float, Float) {
        let FEEDBACK: Float = 0.78
        let DAMP: Float = 0.36
        let monoIn = (inL + inR) * 0.25
        var outL: Float = 0
        var outR: Float = 0
        for i in 0 ..< 4 {
            let il = combIdxL[i]
            let yl = combL[i][il]
            combDampL[i] = yl * (1.0 - DAMP) + combDampL[i] * DAMP
            combL[i][il] = monoIn + combDampL[i] * FEEDBACK
            combIdxL[i] = (il + 1) % combL[i].count
            outL += yl
            let ir = combIdxR[i]
            let yr = combR[i][ir]
            combDampR[i] = yr * (1.0 - DAMP) + combDampR[i] * DAMP
            combR[i][ir] = monoIn + combDampR[i] * FEEDBACK
            combIdxR[i] = (ir + 1) % combR[i].count
            outR += yr
        }
        for i in 0 ..< 2 {
            let il = apIdxL[i]
            let bl = apL[i][il]
            apL[i][il] = outL + bl * 0.5
            outL = bl - outL * 0.5
            apIdxL[i] = (il + 1) % apL[i].count
            let ir = apIdxR[i]
            let br = apR[i][ir]
            apR[i][ir] = outR + br * 0.5
            outR = br - outR * 0.5
            apIdxR[i] = (ir + 1) % apR[i].count
        }
        return (outL * 0.32, outR * 0.32)
    }
}

public final class WarmSoundscape {
    private let sampleRate: Float
    private var voices = [PolyVoice](repeating: PolyVoice(), count: MAX_VOICES)
    private var reverb: WarmReverb
    private var padTargetLevel: Float = 0
    private var padLevel: Float = 0
    private var padRootFreq: Float = 130.81
    private var padCurFreq: Float = 130.81
    private var padPhaseL: [Float] = [0, 0, 0]
    private var padPhaseR: [Float] = [0, 0, 0]
    private var padLfo: Float = 0
    private var musicIdleSecs: Float = 10
    private var panToggle: Float = 1
    private var seed: UInt32 = 0x9E37_79B9

    public init(sampleRate: Int) {
        let sr = max(sampleRate, 8_000)
        self.sampleRate = Float(sr)
        reverb = WarmReverb(sampleRate: sr)
    }

    private static func pitchToHz(_ pitch: UInt8) -> Float {
        Float(261.626 * pow(2.0, (Double(pitch) - 53.0) / 48.0))
    }

    private func allocVoice() -> Int {
        for (i, v) in voices.enumerated() where !v.active { return i }
        var oldestIdx = 0
        var oldestAge: Float = -1
        for (i, v) in voices.enumerated() where v.age > oldestAge {
            oldestAge = v.age
            oldestIdx = i
        }
        return oldestIdx
    }

    private func nextSeed() -> UInt32 {
        seed = seed &* 1664525 &+ 1013904223
        return max(seed, 1)
    }

    private func spawn(_ voice0: PolyVoice, _ pan: Float, _ rateA: Float, _ rateB: Float) {
        var voice = voice0
        let dt = 1.0 / sampleRate
        voice.active = true
        voice.initRates(pan, dt, rateA, rateB)
        let idx = allocVoice()
        voices[idx] = voice
    }

    public func flushAll() {
        for i in voices.indices where voices[i].active {
            voices[i].hold = 0
            voices[i].attack = 0
            voices[i].decay = 0
            voices[i].release = 0.04
            voices[i].total = 0.04
            voices[i].age = 0
            voices[i].sustain *= 0.4
        }
        padTargetLevel = 0
        musicIdleSecs = 10
    }

    public func hardReset() {
        for i in voices.indices { voices[i].active = false }
        reverb.clear()
        padLevel = 0
        padTargetLevel = 0
        musicIdleSecs = 10
    }

    public func handleEvent(_ ev: SoundEvent) {
        switch ev {
        case let .sound(channel, amplitude, pitch, _): triggerSound(channel, amplitude, pitch)
        case .flushAll: flushAll()
        default: break
        }
    }

    private func voice(_ kind: VoiceKind, freq: Float, freqEnd: Float, amp: Float, attack: Float, decay: Float,
                       sustain: Float, hold: Float, release: Float, lpStart: Float, lpEnd: Float,
                       rng: UInt32? = nil) -> PolyVoice {
        var v = PolyVoice()
        v.kind = kind
        v.freq = freq
        v.freqEnd = freqEnd
        v.amp = amp
        v.attack = attack
        v.decay = decay
        v.sustain = sustain
        v.hold = hold
        v.release = release
        v.lpCutoffStart = lpStart
        v.lpCutoffEnd = lpEnd
        if let rng { v.rng = rng }
        return v
    }

    private func triggerSound(_ chanWord: UInt16, _ amplitude: Int16, _ pitch: UInt8) {
        let ch = Int(chanWord & 3)
        if ch == 0 {
            if pitch == 4 && amplitude < 0 {
                let distGain = min(max(Float(-amplitude) / 15.0, 0.15), 1.0)
                let rng = nextSeed()
                let pan = (Float(rng & 0xFF) / 255.0 - 0.5) * 0.35
                spawn(voice(.rockThud, freq: 118, freqEnd: 42, amp: 0.34 * distGain, attack: 0.004, decay: 0.08,
                            sustain: 0.25, hold: 0.02, release: 0.16, lpStart: 680, lpEnd: 180, rng: rng), pan, 16, 11)
            } else if pitch == 6 && amplitude < 0 {
                let rng = nextSeed()
                spawn(voice(.deathImpact, freq: 145, freqEnd: 34, amp: 0.44, attack: 0.003, decay: 0.12,
                            sustain: 0.35, hold: 0.06, release: 0.38, lpStart: 1400, lpEnd: 160, rng: rng), 0, 7.5, 0)
            } else if pitch == 1 && amplitude > 0 {
                let rng = nextSeed()
                spawn(voice(.monsterCrush, freq: 260, freqEnd: 58, amp: 0.36, attack: 0.004, decay: 0.10,
                            sustain: 0.25, hold: 0.04, release: 0.22, lpStart: 1600, lpEnd: 260, rng: rng), 0, 12, 14)
            } else if pitch == 10 && amplitude < 0 {
                spawn(voice(.timePulse, freq: 660, freqEnd: 655, amp: 0.20, attack: 0.005, decay: 0.08,
                            sustain: 0.18, hold: 0.01, release: 0.16, lpStart: 2200, lpEnd: 900), 0, 0, 0)
            }
            return
        }
        if ch == 3 && pitch == 200 {
            let freqs: [Float] = [1046.50, 1318.51, 1567.98, 2093.00]
            let pans: [Float] = [-0.35, 0.25, -0.15, 0.40]
            for k in 0 ..< 4 {
                let kf = Float(k)
                spawn(voice(.diamondChime, freq: freqs[k], freqEnd: freqs[k], amp: 0.14 / (1.0 + kf * 0.22),
                            attack: 0.004 + kf * 0.016, decay: 0.14, sustain: 0.22, hold: 0.02,
                            release: 0.55 + kf * 0.08, lpStart: 5400, lpEnd: 2400), pans[k], 6, 0)
            }
            return
        }
        let rawFreq = Self.pitchToHz(pitch)
        musicIdleSecs = 0
        padTargetLevel = 0.038
        switch ch {
        case 1:
            let freq = rawFreq > 980 ? rawFreq * 0.5 : rawFreq
            let pan = min(max((Float(pitch) - 120.0) / 140.0, -0.28), 0.28)
            spawn(voice(.lead, freq: freq, freqEnd: freq, amp: 0.17, attack: 0.008, decay: 0.16, sustain: 0.44,
                        hold: 0.09, release: 0.44, lpStart: 4200, lpEnd: 1650), pan, 9, 14)
        case 2:
            let freq = rawFreq > 520 ? rawFreq * 0.25 : rawFreq * 0.5
            panToggle = -panToggle
            let pan = 0.30 * panToggle
            spawn(voice(.harmony, freq: freq, freqEnd: freq, amp: 0.12, attack: 0.018, decay: 0.18, sustain: 0.46,
                        hold: 0.10, release: 0.52, lpStart: 2400, lpEnd: 880), pan, 7, 0)
        default:
            let freq = rawFreq > 240 ? rawFreq * 0.5 : rawFreq
            var root = freq
            while root > 190 { root *= 0.5 }
            while root < 75 { root *= 2.0 }
            padRootFreq = root
            spawn(voice(.bass, freq: freq, freqEnd: freq, amp: 0.17, attack: 0.010, decay: 0.15, sustain: 0.52,
                        hold: 0.09, release: 0.36, lpStart: 1200, lpEnd: 420), -0.05, 0, 0)
        }
    }

    public func nextStereoSample(_ sampleRate: Double) -> (Float, Float) {
        let sr = Float(sampleRate)
        let dt = 1.0 / sr
        var dryL: Float = 0
        var dryR: Float = 0
        for i in voices.indices where voices[i].active {
            let (vl, vr) = voices[i].sample(dt, sr)
            dryL += vl
            dryR += vr
        }
        musicIdleSecs += dt
        if musicIdleSecs > 1.2 { padTargetLevel = 0 }
        let smooth = min(dt * 2.2, 1.0)
        padLevel += (padTargetLevel - padLevel) * smooth
        padCurFreq += (padRootFreq - padCurFreq) * min(dt * 3.5, 1.0)
        if padLevel > 0.0005 {
            padLfo = (padLfo + 0.18 * dt).truncatingRemainder(dividingBy: 1.0)
            let shimmer = 0.85 + 0.15 * sinf(padLfo * TAU)
            let RATIOS: [Float] = [1.0, 1.4983, 2.0]
            let WEIGHTS: [Float] = [0.46, 0.30, 0.24]
            var padL: Float = 0
            var padR: Float = 0
            for i in 0 ..< 3 {
                let det = 0.0028 * (Float(i) + 1.0)
                let base = padCurFreq * RATIOS[i]
                padPhaseL[i] = (padPhaseL[i] + base * (1.0 - det) * dt).truncatingRemainder(dividingBy: 1.0)
                padPhaseR[i] = (padPhaseR[i] + base * (1.0 + det) * dt).truncatingRemainder(dividingBy: 1.0)
                padL += sinf(padPhaseL[i] * TAU) * WEIGHTS[i]
                padR += sinf(padPhaseR[i] * TAU) * WEIGHTS[i]
            }
            let gain = padLevel * shimmer
            dryL += padL * gain
            dryR += padR * gain
        }
        let (wetL, wetR) = reverb.process(dryL, dryR)
        let mixL = dryL * 0.78 + wetL * 0.42
        let mixR = dryR * 0.78 + wetR * 0.42
        return (tanhf(mixL * 1.15), tanhf(mixR * 1.15))
    }
}
