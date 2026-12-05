import type { AvatarState } from "./avatar-state";

interface Pose {
  tilt: number;
  gazeX: number;
  gazeY: number;
  eyeHeight: number;
  sway: number;
  nod: number;
}
const resting: Pose = { tilt: 0, gazeX: 0, gazeY: 0, eyeHeight: 1, sway: .7, nod: 0 };
const poses: Record<AvatarState, Pose> = {
  idle: resting,
  thinking: { ...resting, tilt: -3.5, gazeX: 2, gazeY: -1.4, eyeHeight: .87, sway: 3.7 },
  responding: { ...resting, nod: 4, eyeHeight: 1.06 },
  working: { ...resting, gazeX: 1.4, gazeY: -1, sway: 2.5 },
  sending: { ...resting, tilt: 2, gazeX: 2, eyeHeight: .85 },
  queued: { ...resting, gazeX: -1.5, eyeHeight: .65 },
  waiting: { ...resting, tilt: -2, gazeY: -1.8 },
  failed: { ...resting, tilt: 3, gazeY: 1.5, eyeHeight: .6 },
  interrupted: { ...resting, gazeX: -2, eyeHeight: .45 },
};

export function createAvatarMotion(initial: AvatarState) {
  let state = initial, from = poses[state], to = poses[state], changed = -400;
  function sample(time: number): Pose {
    const t = Math.max(0, Math.min(1, (time - changed) / 400));
    if (t === 1) return to;
    const mix = (key: keyof Pose) => from[key] + (to[key] - from[key]) * t * t * (3 - 2 * t);
    return { tilt: mix("tilt"), gazeX: mix("gazeX"), gazeY: mix("gazeY"),
      eyeHeight: mix("eyeHeight"), sway: mix("sway"), nod: mix("nod") };
  }
  return (next: AvatarState, time: number, moving: boolean) => {
    if (next !== state) {
      from = sample(time); to = poses[next]; state = next; changed = time;
    }
    if (!moving) changed = time - 400;
    const pose = sample(time);
    const phase = time * Math.PI * 2 / 3000;
    const wave = moving ? Math.sin(phase) : 0;
    const slow = moving ? Math.sin(phase / 2) : 0;
    const nod = moving ? pose.nod * (1 - Math.cos(time * Math.PI * 2 / 1100)) / 2 : 0;
    const blink = moving ? Math.max(0, 1 - Math.abs(time % 5200 - 1800) / 145) : 0;
    return { x: 1.3 * slow, y: -2 * wave + nod, angle: pose.tilt + pose.sway * slow,
      gazeX: pose.gazeX, gazeY: pose.gazeY + nod * .35, eyeHeight: pose.eyeHeight * (1 - .84 * blink) };
  };
}
