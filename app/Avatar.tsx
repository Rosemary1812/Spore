import { Canvas, cleanup, computed, createAnimatedValue, Easing, effect, Path2D, reduceMotion, signal, untracked, View, type AnimatedNode, type AnimatedValue, type CanvasRenderingContext2D } from "nsh";
import { currentWindow } from "nsh/desktop";
import { avatarLabels, type AvatarState } from "./avatar-state";
import { ambient, avatarLayout, colors, createAvatarMotion, headsetColors, perspectives } from "./avatar-art";

const body = new Path2D(avatarLayout.body.path);
const shell = new Path2D("M35.5 -10.5h.5a6 6 0 0 1 6 6v11a6 6 0 0 1 -6 6h-.5a6 6 0 0 1 -6 -6v-11a6 6 0 0 1 6 -6Z");
const inset = new Path2D("M35.75 -6.5a3 3 0 0 1 3 3v7a3 3 0 0 1 -6 0v-7a3 3 0 0 1 3 -3Z");
const cable = new Path2D("M33.8 13C33.2 19.5 25.6 23 22.4 21.5");
const mic = new Path2D("M19.4 19.1h3.6a2.4 2.4 0 0 1 0 4.8h-3.6a2.4 2.4 0 0 1 0 -4.8Z");
function headset(cx: CanvasRenderingContext2D, yaw: AnimatedNode, pitch: AnimatedNode) {
  cx.save(); cx.translate(50, 50); cx.scale(39 / 32, 39 / 32);
  cx.translate(0, pitch.mul(-.25)); cx.rotate(yaw.mul(-.12 * Math.PI / 180));
  cx.lineCap = "round"; cx.lineJoin = "round";
  cx.save(); cx.translate(35.75, 1); cx.rotate(-4 * Math.PI / 180); cx.translate(-35.75, -1);
  cx.fillStyle = headsetColors.fill; cx.strokeStyle = colors.eye!; cx.lineWidth = 1.8; cx.fill(shell); cx.stroke(shell);
  cx.fillStyle = headsetColors.inset; cx.fill(inset); cx.restore();
  cx.strokeStyle = headsetColors.fill; cx.lineWidth = 2.2; cx.stroke(cable);
  cx.translate(21.2, 21.5); cx.rotate(-6 * Math.PI / 180); cx.translate(-21.2, -21.5);
  cx.fillStyle = headsetColors.trim; cx.strokeStyle = colors.eye!; cx.lineWidth = 1.8; cx.fill(mic); cx.stroke(mic);
  cx.restore();
}
// Share a bounded canvas clock; no timer remains when all avatars are paused/unmounted.
const readers = new Set<(now: number) => void>();
let timer: number | undefined;
function subscribe(read: (now: number) => void) {
  readers.add(read);
  timer ??= setInterval(() => { const now = Date.now(); for (const reader of readers) reader(now); }, 1000 / 30);
  return () => { readers.delete(read); if (!readers.size) { if (timer !== undefined) clearInterval(timer); timer = undefined; } };
}
export function Avatar(p: { state: AvatarState; size: number; static?: boolean; engaged?: boolean; id?: string; tint?: string; name?: string }) {
  const hovered = signal(false), window = currentWindow();
  const current = computed(() => p.state);
  const live = computed(() => !p.static && !reduceMotion() && (window.state()?.visible ?? true) && !(window.state()?.minimized ?? false));
  const motion = createAvatarMotion(current());
  let elapsed = 0;
  const frame = signal(motion(current(), elapsed, live(), false).eyes);
  const draw = () => {
    const eyes = motion(current(), elapsed, live(), false).eyes;
    if (eyes !== untracked(frame)) frame.set(eyes);
  };
  const breathe = createAnimatedValue(0), bob = createAnimatedValue(0), sway = createAnimatedValue(0), hover = createAnimatedValue(0);
  const bodyY = createAnimatedValue(0), bodyX = createAnimatedValue(1), bodyScaleY = createAnimatedValue(1), angle = createAnimatedValue(0);
  const yaw = createAnimatedValue(perspectives[current()].yaw), pitch = createAnimatedValue(perspectives[current()].pitch);
  const values = [breathe, bob, sway, hover, bodyY, bodyX, bodyScaleY, angle, yaw, pitch];
  const settle = (value: AnimatedValue, to: number, duration: number, delay = 0) => {
    if (live()) void value.timing(to, { duration, delay, easing: Easing.bezier(.22, .75, .25, 1) }); else value.set(to);
  };
  const loop = (value: AnimatedValue, channel: "breathe" | "bob" | "sway", state: AvatarState, duration: number) => {
    // Sample the original phase-shifted CSS curve once; playback stays on the UI thread.
    void value.keyframes(Array.from({ length: 257 }, (_, i) => ambient(state, elapsed + duration * i / 256)[channel]), { duration, iterations: "infinite", easing: "linear", frameRate: 30 });
  };
  effect(() => { if (live()) loop(breathe, "breathe", "idle", 9600); else breathe.set(0); });
  effect(() => {
    const state = current();
    if (!live()) { bob.set(0); sway.set(0); return; }
    loop(bob, "bob", state, state === "responding" ? 5600 : 12800);
    loop(sway, "sway", state, 12800);
  });
  effect(() => {
    const state = current(), active = live(), view = perspectives[state];
    const delay = state === "failed" ? 0 : 70;
    settle(bodyY, active ? state === "thinking" ? -.6 : state === "failed" ? 4 : 0 : 0, 460, delay);
    settle(bodyX, active ? state === "thinking" ? .992 : state === "failed" ? 1.035 : 1 : 1, 460, delay);
    settle(bodyScaleY, active ? state === "thinking" ? 1.008 : state === "failed" ? .92 : 1 : 1, 460, delay);
    settle(angle, active && state === "thinking" ? -1.5 : 0, 460, delay);
    settle(yaw, reduceMotion() ? 0 : view.yaw, 380); settle(pitch, reduceMotion() ? 0 : view.pitch, 380);
  });
  effect(() => { const active = live() && (hovered() || p.engaged); settle(hover, active ? 1 : 0, active ? 220 : 160); });
  cleanup(() => { for (const value of values) void value.stop(); });
  effect(draw);
  effect(() => {
    if (!live()) return;
    let previous = Date.now();
    return subscribe(now => { elapsed += now - previous; previous = now; draw(); });
  });
  return <View testID={p.id} accessibilityLabel={`${p.name ?? "小满"}，${avatarLabels[p.state]}`} role="image" onMouseEnter={() => hovered.set(true)} onMouseLeave={() => hovered.set(false)} style={{ width: p.size, height: p.size }}>
    <Canvas testID={`${p.id ?? "avatar"}-${p.state}-${live() ? "animated" : "still"}`} style={{ position: "absolute", left: -p.size * .12, top: -p.size * .12, width: p.size * 1.24, height: p.size * 1.24 }} draw={cx => {
      const eyes = frame();
      // Wuu's SVG uses visible overflow: the single earpiece extends past x=100.
      cx.translate(p.size * .12, p.size * .12);
      cx.scale(p.size / 100, p.size / 100); cx.save();
      cx.translate(50, bodyY.add(65)); cx.rotate(angle.mul(Math.PI / 180));
      cx.scale(bodyX, bodyScaleY); cx.translate(-50, -65);
      cx.translate(50, hover.mul(-.8).add(50)); cx.scale(hover.mul(.025).add(1), hover.mul(.025).add(1));
      cx.scale(breathe.mul(.012).add(1), breathe.mul(-.012).add(1));
      cx.translate(0, bob); cx.rotate(sway.mul(Math.PI / 180)); cx.translate(-50, -50);
      cx.fillStyle = p.tint ?? colors.head!; cx.fill(body);
      cx.fillStyle = colors.eye!; for (const path of eyes) cx.fill(new Path2D(path));
      headset(cx, yaw, pitch); cx.restore();
    }} />
  </View>;
}
