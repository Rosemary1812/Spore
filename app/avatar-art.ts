import { layout } from "./vendor/blobatar/styles/blob";
import { traits } from "./vendor/blobatar/traits";
import { palette, mixHex } from "./vendor/blobatar/color";
import { bakePose, idle, type Pose } from "./vendor/blobatar/expression";
import { surfaceEye } from "./vendor/blobatar/surface";
import { motionVars } from "./vendor/blobatar/animate";
import type { AvatarState } from "./avatar-state";

// Wuu Personal's default identity, from PluginAvatar → AgentAvatarMark → WuuMascot.
export const identity = "agent-avatar:mascot-v1:round:headset:222";
export const identityTraits = {
  shape: .1,
  "eye.rx": (86 / 900 - .075) / (.11 - .075),
  "eye.ratio": (184 / 86 - 1.9) / (2.8 - 1.9),
  "eye.gap": 0, "eye.n": 0, "eye.lean": .5,
  "eye.scale": .4782608695652174, "eye.stretch": .45454545454545453,
  "eye.dy": .5, "eye.lean2": .5,
};
const reader = traits(identity, true, identityTraits);
export const avatarLayout = layout(reader);
export const colors = palette(222);
const accessory = palette(14).head!;
export const headsetColors = { fill: accessory, inset: mixHex(accessory, "#ffffff", .38), trim: mixHex(accessory, "#ffffff", .24) };
const phases = motionVars(reader);
const phase = (key: string) => -parseFloat(phases[key]!);
function expression(eyes: Partial<Pose> = {}): Pose {
  return { ...idle.p, ...eyes, edx: 0, esx: (eyes.esx ?? 1) * 1.22, esy: (eyes.esy ?? 1) * 1.5,
    esx2: (eyes.esx2 ?? 0) * 1.22, esy2: (eyes.esy2 ?? 0) * 1.5, lock: 1 };
}
export const expressions: Record<AvatarState, Pose> = {
  idle: expression(), thinking: expression({ esy: .84, esy2: -.08, tilt: 5 }),
  responding: expression({ esy: 1.1, esx: .94, tilt: -2 }), sending: expression({ esy: .82, tilt: -5 }),
  queued: expression({ esy: .48 }), waiting: expression({ esy: 1.04, esy2: -.28, tilt2: -7 }),
  failed: expression({ esy: .58, tilt: -12 }), interrupted: expression({ esy: .32, tilt: 2 }),
  working: expression({ esy: 1.02 }),
};
export const perspectives: Record<AvatarState, { yaw: number; pitch: number }> = {
  idle: { yaw: 0, pitch: 2 }, thinking: { yaw: 20, pitch: 15 }, responding: { yaw: 0, pitch: 2 },
  sending: { yaw: 26, pitch: -2 }, queued: { yaw: -18, pitch: 2 }, waiting: { yaw: 0, pitch: 10 },
  failed: { yaw: 0, pitch: -14 }, interrupted: { yaw: -22, pitch: -6 }, working: { yaw: 12, pitch: -10 },
};
export function eyePaths(pose: Pose, yaw: number, pitch: number, lid = 1) {
  const posed = bakePose(avatarLayout, { ...pose, esy: pose.esy * lid, esy2: pose.esy2 * lid }).l;
  return posed.eyes.map(eye => surfaceEye(eye, avatarLayout.face, { yaw, pitch, strength: 1 }).path);
}
const clamp = (n: number) => Math.max(0, Math.min(1, n));
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
function bezier(t: number, x1: number, y1: number, x2: number, y2: number) {
  t = clamp(t);
  const curve = (u: number, a: number, b: number) => 3 * (1 - u) ** 2 * u * a + 3 * (1 - u) * u * u * b + u ** 3;
  let lo = 0, hi = 1;
  for (let i = 0; i < 16; i++) { const mid = (lo + hi) / 2; if (curve(mid, x1, x2) < t) lo = mid; else hi = mid; }
  return t === 0 || t === 1 ? t : curve((lo + hi) / 2, y1, y2);
}
const ease = (t: number) => bezier(t, .42, 0, .58, 1);
const morphEase = (t: number) => bezier(t, .22, .75, .25, 1);
function progress(time: number, duration: number, alternate = false) {
  const cycle = time / duration, part = cycle % 1;
  return alternate && Math.floor(cycle) % 2 ? 1 - part : part;
}
function keyframes(t: number, frames: readonly (readonly [number, number])[], linear = false) {
  for (let i = 1; i < frames.length; i++) {
    const [end, b] = frames[i]!, [start, a] = frames[i - 1]!;
    if (t <= end) return mix(a, b, linear ? (t - start) / (end - start) : ease((t - start) / (end - start)));
  }
  return frames[frames.length - 1]![1];
}
const blink = [[0, 1], [.94, 1], [.965, .12], [1, 1]] as const;
const scanX = [[0, 0], [.35, 0], [.39, -2.5], [.53, -2.5], [.65, 0], [.79, 2], [.90, 2], [1, 0]] as const;
const scanY = [[0, 0], [.35, 0], [.39, 1], [.53, 1], [.65, 0], [.79, -.5], [.90, -.5], [1, 0]] as const;
const nod = [[0, 0], [.22, 1.6], [.4, -.6], [.6, 0], [1, 0]] as const;
function target(state: AvatarState) {
  return { ...expressions[state], ...perspectives[state],
    bodyY: state === "thinking" ? -.6 : state === "failed" ? 4 : 0,
    bodyX: state === "thinking" ? .992 : state === "failed" ? 1.035 : 1,
    bodyScaleY: state === "thinking" ? 1.008 : state === "failed" ? .92 : 1,
    angle: state === "thinking" ? -1.5 : 0 };
}
export function ambient(state: AvatarState, time: number) {
  const breathe = ease(progress(time + phase("--mo-phase"), 4800, true));
  const bobTime = time + phase("--mo-bob-phase");
  return {
    breathe,
    bob: state === "responding" ? keyframes(progress(bobTime, 2800, true), nod)
      : mix(state === "thinking" ? -.2 : .4, state === "thinking" ? -1 : -.8, ease(progress(bobTime, 6400, true))),
    sway: state === "thinking" ? mix(-1, 1, ease(progress(bobTime, 6400, true))) : 0,
  };
}
type Channels = ReturnType<typeof target>;
const bodyChannels = new Set<keyof Channels>(["bodyY", "bodyX", "bodyScaleY", "angle"]);
/** CSS clocks ported from plugin-avatar.css; geometry is the unmodified Wuu renderer. */
export function createAvatarMotion(initial: AvatarState) {
  let state = initial, from = target(initial), to = target(initial), changed = -1000, bobChanged = 0;
  let hoverFrom = 0, hoverTo = 0, hoverChanged = -1000;
  let eyeSignature = "", paths: string[] = [];
  const sample = (time: number): Channels => {
    const result = { ...to };
    for (const key of Object.keys(result) as (keyof Channels)[]) {
      const body = bodyChannels.has(key);
      const delay = body && state !== "failed" ? 70 : 0;
      result[key] = mix(from[key], to[key], morphEase((time - changed - delay) / (body ? 460 : 380)));
    }
    return result;
  };
  const hoverAt = (time: number) => mix(hoverFrom, hoverTo, morphEase((time - hoverChanged) / (hoverTo ? 220 : 160)));
  return (next: AvatarState, time: number, moving: boolean, hovered: boolean) => {
    if (next !== state) {
      from = sample(time); to = target(next); changed = time;
      if (state === "thinking" || state === "responding" || next === "thinking" || next === "responding") bobChanged = time;
      state = next;
    }
    if (Number(hovered) !== hoverTo) { hoverFrom = hoverAt(time); hoverTo = Number(hovered); hoverChanged = time; }
    if (!moving) { from = to; changed = time - 1000; hoverFrom = hoverTo = 0; }
    const pose = moving ? sample(time) : to;
    const breathe = moving ? ease(progress(time + phase("--mo-phase"), 4800, true)) : 0;
    const bobTime = time - bobChanged + phase("--mo-bob-phase");
    const bob = moving ? next === "responding" ? keyframes(progress(bobTime, 2800, true), nod)
      : mix(next === "thinking" ? -.2 : .4, next === "thinking" ? -1 : -.8, ease(progress(bobTime, 6400, true))) : 0;
    const sway = moving && next === "thinking" ? mix(-1, 1, ease(progress(bobTime, 6400, true))) : 0;
    const lid = moving ? keyframes(progress(time + phase("--mo-blink-phase"), 6200), blink, true) : 1;
    const glance = progress(time + phase("--mo-saccade-phase"), 12000);
    const yaw = pose.yaw + (moving ? keyframes(glance, scanX) : 0);
    const pitch = pose.pitch - (moving ? keyframes(glance, scanY) : 0);
    const signature = [pose.esx, pose.esy, pose.esx2, pose.esy2, pose.tilt, pose.tilt2, yaw, pitch, lid].join(",");
    if (signature !== eyeSignature) { paths = eyePaths(pose, yaw, pitch, lid); eyeSignature = signature; }
    return { ...pose, eyes: paths, breathe, bob, sway, hover: moving ? hoverAt(time) : 0, moving };
  };
}
