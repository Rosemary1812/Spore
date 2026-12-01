# Wuu avatar sources

Source: Wuu commit `a8515b245bb60828a667594d6fdc0298c8fc5c91`, `desktop/vendor/blobatar` version `0.2.0-wuu.8`.

The files in `blobatar/` are copied without modification from its `src/` directory. Its MIT license is in `blobatar/LICENSE`.

`../avatar-art.ts` adapts the default identity, expression parameters and perspective settings from `plugins/personal/src/avatar.ts`, `desktop/src/renderer/wuu-mascot-spec.ts`, `WuuMascot.tsx` and `AgentAvatarMark.tsx`. Its animation clocks follow `styles/plugin-avatar.css` and `styles/agent-avatar-feedback.css`. `../Avatar.tsx` ports the round headset from `WuuMascotAccessories.tsx` and `styles/wuu-mascot.css` to NSH Canvas. Wuu's MIT license is preserved in `WUU-LICENSE`.

Personal uses `disableMorph`: the canonical silhouette stays fixed. The native adapter retains the original eye-contour projection, color calculation, seeded phases and expression interpolation. Body motion uses phase-shifted native keyframes; eye projection updates at up to 30 fps only when its parameters change. It stops its shared clock when hidden/minimized or reduced motion is enabled, and keeps hover/focus and click handling in native NSH views.
