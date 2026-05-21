# Deskmates Office Scene Redesign — Design Spec

**Date:** 2026-05-18
**Status:** Approved direction, pending implementation

## Goal

Replace the emoji-based CSS grid of session cards with a unified 3/4 isometric pixel-art office scene built from sprite assets. Visual fidelity should evoke a real office room, not a portrait grid.

## Visual direction (locked)

- **Style:** pixel art, 3/4 top-down isometric (Stardew Valley / Habbo reference)
- **Palette:** 16-color, anchored on uploaded character (blue mohawk, orange skin, red mouth, light blue shirt)
- **Rendering:** 2× display scale, CSS `image-rendering: pixelated` (no blur)
- **Animation:** 2-frame loops per pose, ~800ms cycle, CSS-driven (no JS frame ticking)

## Assets (already in repo)

```
src/assets/sprites/
├── employee/  run-1,2 · wait-1,2 · idle-1,2  (24×32 each)
├── furniture/ desk-base · chair-back · chair-empty
├── tiles/     floor · wall  (32×32 seamless)
├── decor/     plant · cooler · whiteboard · coffeemachine · printer · banana
└── ui/        bubble-question · bubble-zzz  (16×16)
```

## Scene composition (revised 2026-05-18 after first impl)

The office is a **fixed room** with **6 baked-in desk slots** (3×2 layout, two rows facing each other across a center aisle). Sessions don't create their own desk tiles — they only populate empty slots. The room (floor, walls, all 6 desks + chairs, decor) is always rendered identically.

Layers, from back to front:

1. **Background** — tiled floor + wall band at top (always visible)
2. **Wall decor strip** — whiteboard, coffee machine, printer (fixed positions on wall)
3. **Slot 1–6** — each slot is a fixed position with: chair-back sprite + desk-base sprite + optional employee sprite (when a session occupies it). Chair is always shown; desk is always shown; employee only when slot is occupied.
4. **Floor decor** — plant (bottom-left corner), water cooler (bottom-right corner), banana (center-bottom aisle Easter egg)

Slot assignment: sessions are sorted by age_sec (newest first, scanner already sorts this way) and assigned to slots 1→6 in order. If active session count > 6, slots 7+ become an overflow count in the header (`+N more` badge).

Each slot is a z-stack:

```
z0  slot container (transparent, absolute-positioned in room)
z1  chair-back        (always shown)
z2  employee sprite   (only when occupied; animated frame swap per status)
z3  desk-base         (always shown; hides employee's lower body)
z4  bubble overlay    (? or Z when status warrants)
```

The `chair-empty` sprite generated in Section 2 is unused in this revision — `chair-back` alone serves both empty and occupied states.

## State → sprite mapping

| status   | employee sprite (animated) | chair      | bubble overlay         |
|----------|----------------------------|------------|------------------------|
| running  | run-1 ↔ run-2              | chair-back | —                      |
| waiting  | wait-1 ↔ wait-2            | chair-back | bubble-question (bob)  |
| idle     | idle-1 ↔ idle-2            | chair-back | bubble-zzz (fade)      |
| offline  | (filtered out upstream)    | —          | —                      |

Header bar still shows `N working · M off` aggregate (unchanged from current App.jsx logic).

## Component breakdown

| File | Action | Purpose |
|---|---|---|
| `src/App.jsx` | Trim | Keep top bar + state subscription; delegate floor to OfficeScene |
| `src/OfficeScene.jsx` | New | Background layer + desk grid container + decor sprinkling |
| `src/Desk.jsx` | Rewrite | Sprite z-stack for one SessionView; no emoji |
| `src/Decor.jsx` | New | Picks a decor sprite for an empty cell (deterministic by index) |
| `src/office.css` | Rewrite | Layer positioning, sprite frame animations, pixelated rendering |
| `src-tauri/tauri.conf.json` | Edit window dims | Default 640×420, min 320×240 (was 520×360 / 280×200) |

## Animation technique

CSS `@keyframes` + `animation-timing-function: steps(2, jump-none)` on a 2-frame `background-image` switch. Each animated sprite has two PNG files and the animation flips between them. No sprite-sheet packing — keeps assets editable individually.

Example (conceptual, real CSS in implementation):

```css
.employee--running {
  animation: run-cycle 800ms steps(2) infinite;
}
@keyframes run-cycle {
  0%   { background-image: url('.../run-1.png'); }
  50%  { background-image: url('.../run-2.png'); }
}
```

## Files NOT touched (non-goals)

- All Rust (`model.rs`, `parser.rs`, `scanner.rs`, `main.rs`) — backend data shape unchanged
- Tauri commands & event flow unchanged
- Agent CC/CX badges stay as small text labels (no per-agent character variants this round)

## Out of scope (deferred)

- "Sink to desktop layer" (still pre-existing TODO from README)
- Per-agent character color variants (would need ×2 sprite set)
- Token cost conversion display
- Theme switcher / alternate art styles
- Window size persistence

## Risks / open questions

1. **Sprite size assumption** — assumes generated assets land near 24×32 / 32×32 / 96×48. If user generated larger high-res "pixel-art-styled" PNGs (e.g. 1024×1024 from Midjourney without downscale), CSS will need to downsample via `width`/`height` + `image-rendering: pixelated`, which mostly works but loses true pixel crispness. Verify after first render.
2. **Floor tile seamlessness** — if tiles weren't generated truly seamless, visible grid lines will appear. Easy fix: regenerate that one tile, swap file. No code change.
3. **Decor placement randomness** — using deterministic hash of cell index means decor stays in same spot across rerenders, but new sessions appearing can shift cell indices and visually "move" decor. Acceptable; flag if jarring in practice.
