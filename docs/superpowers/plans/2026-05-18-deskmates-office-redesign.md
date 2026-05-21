# Deskmates Office Scene Redesign — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the current emoji-based session card grid with a unified 3/4 isometric pixel-art office scene using the sprite assets already in `src/assets/sprites/`.

**Architecture:** Pure CSS-driven sprite rendering. React components emit a z-stack of empty divs with class names; `office.css` does sprite placement, sizing (`background-image` + `image-rendering: pixelated`), and 2-frame keyframe animation. Backend data model and Tauri commands unchanged.

**Tech Stack:** React 18 (JSX), Vite 5 (handles sprite asset URLs via CSS `url()`), Tauri 2 (window config), CSS Grid for desk layout, CSS keyframes for animation.

**Project note:** Not a git repository — plan omits commit steps. Verification per task = launch `npm run tauri dev`, inspect window, compare with intent.

---

## File Structure

| File | Action | Purpose |
|---|---|---|
| `src-tauri/tauri.conf.json` | Modify (lines 17–19) | Bump window default & min dimensions |
| `src/office.css` | Full rewrite | Pixelated rendering, scene layers, sprite placement, animations |
| `src/Desk.jsx` | Full rewrite | Render sprite z-stack instead of emoji |
| `src/OfficeScene.jsx` | Create | Scene wrapper: floor + wall + decor + desk grid |
| `src/Decor.jsx` | Create | Renders a single decor sprite at a named position |
| `src/App.jsx` | Modify (lines 35–55) | Delegate floor rendering to `<OfficeScene>` |

---

## Task 1: Bump window dimensions

**Files:**
- Modify: `src-tauri/tauri.conf.json:17-19`

- [ ] **Step 1: Edit window dimensions**

Open `src-tauri/tauri.conf.json`. Replace the window block (lines 14–28) with:

```json
      {
        "title": "Deskmates",
        "width": 640,
        "height": 420,
        "minWidth": 320,
        "minHeight": 240,
        "resizable": true,
        "transparent": true,
        "decorations": false,
        "alwaysOnTop": true,
        "shadow": false,
        "skipTaskbar": true
      }
```

Only `width`, `height`, `minWidth`, `minHeight` change. Other props stay.

- [ ] **Step 2: Verify dev server launches with new size**

Run: `npm run tauri dev`
Expected: window opens at 640×420. Title bar reads "Deskmates". Resize down — should refuse to go below 320×240. Close the window when verified.

---

## Task 2: Rewrite `office.css` (baseline + sprite layout, no animation yet)

**Files:**
- Modify: `src/office.css` (full rewrite)

- [ ] **Step 1: Replace `office.css` contents**

Open `src/office.css`. Replace the entire file with:

```css
/* src/office.css
   Pixel-art office scene. Background tiles + sprite z-stack per desk. */

* {
  margin: 0;
  padding: 0;
  box-sizing: border-box;
}

html,
body,
#root {
  height: 100%;
  background: transparent;
  font-family: -apple-system, "SF Pro Text", system-ui, sans-serif;
  user-select: none;
  overflow: hidden;
  /* pixel-perfect sprite scaling everywhere */
  image-rendering: pixelated;
  image-rendering: crisp-edges;
}

/* --- outer shell: window background + drag handle bar --- */
.office {
  height: 100%;
  display: flex;
  flex-direction: column;
  background-color: #2a2d3a;
  background-image: url("./assets/sprites/tiles/floor.png");
  background-repeat: repeat;
  background-size: 64px 64px;
  border-radius: 10px;
  border: 1px solid #ffffff14;
  overflow: hidden;
  color: #e8e8ec;
  position: relative;
}

.office__bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  background: #00000055;
  font-size: 11px;
  -webkit-app-region: drag;
  position: relative;
  z-index: 10;
}
.office__title {
  font-weight: 600;
  letter-spacing: 0.02em;
}
.office__count {
  margin-left: auto;
  opacity: 0.6;
}
.office__pin {
  -webkit-app-region: no-drag;
  background: none;
  border: none;
  cursor: pointer;
  font-size: 12px;
  color: inherit;
}

/* --- wall band: decor strip across the top --- */
.office__wall {
  height: 72px;
  background-image: url("./assets/sprites/tiles/wall.png");
  background-repeat: repeat;
  background-size: 64px 64px;
  border-bottom: 2px solid #00000033;
  display: flex;
  align-items: flex-end;
  justify-content: space-around;
  padding: 0 16px 4px;
  position: relative;
  z-index: 2;
}

/* --- desk grid: dynamic reflow of active sessions --- */
.office__grid {
  flex: 1;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
  gap: 8px;
  padding: 16px 16px 24px;
  overflow-y: auto;
  align-content: start;
  position: relative;
  z-index: 1;
}
.office__grid--dense {
  grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
  gap: 4px;
  padding: 10px;
}
.office__empty {
  grid-column: 1 / -1;
  text-align: center;
  opacity: 0.45;
  padding: 30px 0;
  font-size: 11px;
}

/* --- floor-level decor (fixed corner sprites) --- */
.office__floor-decor {
  position: absolute;
  bottom: 4px;
  pointer-events: none;
  z-index: 0;
}
.office__floor-decor--left  { left: 6px; }
.office__floor-decor--right { right: 6px; }
.office__floor-decor--banana {
  left: 50%;
  transform: translateX(-50%);
  bottom: 6px;
}

/* --- one desk tile: sprite z-stack + labels --- */
.desk {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  padding: 4px 2px 2px;
}

.desk__scene {
  position: relative;
  width: 144px;
  height: 96px;
}

/* layer 1: desk */
.desk__desk {
  position: absolute;
  left: 50%;
  bottom: 12px;
  transform: translateX(-50%);
  width: 144px;
  height: 72px;
  background-image: url("./assets/sprites/furniture/desk-base.png");
  background-size: contain;
  background-repeat: no-repeat;
  background-position: center bottom;
  z-index: 1;
}

/* layer 2: chair (peeks behind employee) */
.desk__chair {
  position: absolute;
  left: 50%;
  bottom: 0;
  transform: translateX(-50%);
  width: 48px;
  height: 60px;
  background-image: url("./assets/sprites/furniture/chair-back.png");
  background-size: contain;
  background-repeat: no-repeat;
  background-position: center bottom;
  z-index: 2;
}

/* layer 3: employee */
.desk__employee {
  position: absolute;
  left: 50%;
  bottom: 20px;
  transform: translateX(-50%);
  width: 48px;
  height: 64px;
  background-size: contain;
  background-repeat: no-repeat;
  background-position: center bottom;
  z-index: 3;
}
.desk__employee--running { background-image: url("./assets/sprites/employee/run-1.png"); }
.desk__employee--waiting { background-image: url("./assets/sprites/employee/wait-1.png"); }
.desk__employee--idle    { background-image: url("./assets/sprites/employee/idle-1.png"); }

/* layer 4: bubble overlay */
.desk__bubble {
  position: absolute;
  top: -4px;
  right: 18px;
  width: 22px;
  height: 22px;
  background-size: contain;
  background-repeat: no-repeat;
  z-index: 4;
}
.desk__bubble--question { background-image: url("./assets/sprites/ui/bubble-question.png"); }
.desk__bubble--zzz      { background-image: url("./assets/sprites/ui/bubble-zzz.png"); }

/* labels under the desk */
.desk__label {
  display: flex;
  align-items: baseline;
  gap: 4px;
  font-size: 9px;
  max-width: 140px;
  overflow: hidden;
}
.desk__agent {
  font-weight: 700;
  opacity: 0.55;
  font-size: 8px;
}
.desk__name {
  opacity: 0.85;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.desk__meta {
  font-size: 8px;
  opacity: 0.5;
}

/* dense mode: shrink whole tile */
.desk--dense .desk__scene { width: 88px; height: 60px; }
.desk--dense .desk__desk  { width: 88px; height: 44px; bottom: 8px; }
.desk--dense .desk__chair { width: 30px; height: 38px; }
.desk--dense .desk__employee { width: 30px; height: 40px; bottom: 12px; }
.desk--dense .desk__bubble { width: 14px; height: 14px; right: 10px; }
.desk--dense .desk__label  { font-size: 8px; max-width: 84px; }
.desk--dense .desk__meta   { display: none; }

/* status tint behind the whole tile (subtle) */
.desk--running .desk__scene { filter: drop-shadow(0 0 4px #4ade8044); }
.desk--waiting .desk__scene { filter: drop-shadow(0 0 4px #ffd16644); }
.desk--idle    .desk__scene { opacity: 0.85; }
```

- [ ] **Step 2: Verify CSS loads without breaking current app**

Run: `npm run tauri dev`
Expected: window opens, top bar visible, **floor area is empty or shows old emoji desks broken** — that's fine, `Desk.jsx` hasn't been rewritten yet. The important verification: no console errors about missing CSS files or broken sprite paths. Floor tile texture should be visible as window background. Stop the dev server when verified.

---

## Task 3: Rewrite `Desk.jsx` to render sprite z-stack

**Files:**
- Modify: `src/Desk.jsx` (full rewrite)

- [ ] **Step 1: Replace `Desk.jsx` contents**

Open `src/Desk.jsx`. Replace the entire file with:

```jsx
// src/Desk.jsx
// One desk = one session. Renders a 4-layer sprite z-stack:
//   desk-base → chair-back → employee (per status) → bubble overlay
import { memo } from "react";

const AGENT_TAG = {
  "claude-code": "CC",
  codex: "CX",
};

function fmtAge(sec) {
  if (sec < 60) return `${sec}s`;
  if (sec < 3600) return `${Math.floor(sec / 60)}m`;
  return `${Math.floor(sec / 3600)}h`;
}

function Desk({ session, dense }) {
  const status = session.status;
  const u = session.usage || {};
  const totalTok =
    (u.input ?? 0) + (u.output ?? 0) + (u.cache_read ?? 0) + (u.cache_write ?? 0);

  return (
    <div className={`desk desk--${status} ${dense ? "desk--dense" : ""}`}>
      <div className="desk__scene">
        <div className="desk__desk" />
        <div className="desk__chair" />
        {status !== "offline" && (
          <div className={`desk__employee desk__employee--${status}`} />
        )}
        {status === "waiting" && (
          <div className="desk__bubble desk__bubble--question" />
        )}
        {status === "idle" && (
          <div className="desk__bubble desk__bubble--zzz" />
        )}
      </div>
      <div className="desk__label">
        <span className="desk__agent">{AGENT_TAG[session.agent] ?? "??"}</span>
        <span className="desk__name" title={session.project}>
          {session.project.slice(0, 14)}
        </span>
      </div>
      {!dense && totalTok > 0 && (
        <div className="desk__meta">
          {fmtAge(session.age_sec)} · {(totalTok / 1000).toFixed(1)}k
        </div>
      )}
    </div>
  );
}

export default memo(Desk);
```

- [ ] **Step 2: Verify desks render with sprites**

Run: `npm run tauri dev`
Expected:
- Each active session renders as a desk tile with: visible desk sprite, chair behind, employee sprite on top
- Running session shows `run-1.png` (typing pose)
- Waiting session shows `wait-1.png` + question bubble overlay
- Idle session shows `idle-1.png` + Z bubble overlay
- Sprites are crisp (no blur — pixelated rendering working)
- Sprite positioning roughly correct: employee sits in chair, chair tucks into desk

If a sprite is missing or misaligned, note it in the post-implementation review section. Don't fix sprite positioning at this step — fine-tuning happens in Task 6. Stop the dev server when verified.

---

## Task 4: Add 2-frame animations

**Files:**
- Modify: `src/office.css` (append keyframes + animation rules)

- [ ] **Step 1: Append animation block to `office.css`**

Open `src/office.css`. Append the following block at the end of the file:

```css
/* --- 2-frame sprite animations: swap background-image via @keyframes --- */
.desk__employee--running {
  animation: anim-run 700ms steps(1) infinite;
}
@keyframes anim-run {
  0%, 49%   { background-image: url("./assets/sprites/employee/run-1.png"); }
  50%, 100% { background-image: url("./assets/sprites/employee/run-2.png"); }
}

.desk__employee--waiting {
  animation: anim-wait 1100ms steps(1) infinite;
}
@keyframes anim-wait {
  0%, 49%   { background-image: url("./assets/sprites/employee/wait-1.png"); }
  50%, 100% { background-image: url("./assets/sprites/employee/wait-2.png"); }
}

.desk__employee--idle {
  animation: anim-idle 1800ms steps(1) infinite;
}
@keyframes anim-idle {
  0%, 49%   { background-image: url("./assets/sprites/employee/idle-1.png"); }
  50%, 100% { background-image: url("./assets/sprites/employee/idle-2.png"); }
}

/* bubble float */
.desk__bubble--question {
  animation: anim-bob 1200ms ease-in-out infinite;
}
.desk__bubble--zzz {
  animation: anim-bob 2000ms ease-in-out infinite;
  opacity: 0.85;
}
@keyframes anim-bob {
  0%, 100% { transform: translateY(0); }
  50%      { transform: translateY(-3px); }
}
```

- [ ] **Step 2: Verify animations**

Run: `npm run tauri dev`
Expected:
- Running employee: hands cycle between upper/lower keyboard position ~1.4× per second
- Waiting employee: mouth opens/closes ~1× per second + question bubble bobs up/down
- Idle employee: subtle breathing motion ~0.5× per second + Z bobs slowly
- Offline session: no employee shown, chair visible (current App.jsx filters offline out — chair-only is the fallback if filter changes; for now offline desks won't appear in `active`)

Stop the dev server when verified.

---

## Task 5: Extract `OfficeScene` + add static decor

**Files:**
- Create: `src/Decor.jsx`
- Create: `src/OfficeScene.jsx`
- Modify: `src/App.jsx` (replace floor section, lines ~35–55)

- [ ] **Step 1: Create `src/Decor.jsx`**

Create new file `src/Decor.jsx` with:

```jsx
// src/Decor.jsx
// Renders a single decor sprite at a named slot in the office.
// Pure visual — no data binding.
import { memo } from "react";

const SPRITES = {
  plant:         new URL("./assets/sprites/decor/plant.png", import.meta.url).href,
  cooler:        new URL("./assets/sprites/decor/cooler.png", import.meta.url).href,
  whiteboard:    new URL("./assets/sprites/decor/whiteboard.png", import.meta.url).href,
  coffeemachine: new URL("./assets/sprites/decor/coffeemachine.png", import.meta.url).href,
  printer:       new URL("./assets/sprites/decor/printer.png", import.meta.url).href,
  banana:        new URL("./assets/sprites/decor/banana.png", import.meta.url).href,
};

const SIZES = {
  plant:         { w: 48, h: 64 },
  cooler:        { w: 48, h: 72 },
  whiteboard:    { w: 56, h: 48 },
  coffeemachine: { w: 36, h: 48 },
  printer:       { w: 56, h: 48 },
  banana:        { w: 24, h: 16 },
};

function Decor({ kind, className }) {
  const src = SPRITES[kind];
  const size = SIZES[kind];
  if (!src || !size) return null;
  return (
    <div
      className={`decor decor--${kind} ${className || ""}`}
      style={{
        width: size.w,
        height: size.h,
        backgroundImage: `url(${src})`,
        backgroundSize: "contain",
        backgroundRepeat: "no-repeat",
        backgroundPosition: "center bottom",
      }}
    />
  );
}

export default memo(Decor);
```

- [ ] **Step 2: Create `src/OfficeScene.jsx`**

Create new file `src/OfficeScene.jsx` with:

```jsx
// src/OfficeScene.jsx
// The office room: wall band with decor → desk grid → floor-level decor.
// Receives the active desk children + dense flag from App.
import Decor from "./Decor.jsx";

export default function OfficeScene({ children, dense, isEmpty }) {
  return (
    <>
      <div className="office__wall">
        <Decor kind="whiteboard" />
        <Decor kind="coffeemachine" />
        <Decor kind="printer" />
      </div>
      <div className={`office__grid ${dense ? "office__grid--dense" : ""}`}>
        {isEmpty ? (
          <div className="office__empty">no one&apos;s in yet</div>
        ) : (
          children
        )}
      </div>
      <Decor kind="plant"  className="office__floor-decor office__floor-decor--left" />
      <Decor kind="cooler" className="office__floor-decor office__floor-decor--right" />
      <Decor kind="banana" className="office__floor-decor office__floor-decor--banana" />
    </>
  );
}
```

- [ ] **Step 3: Update `App.jsx` to use `OfficeScene`**

Open `src/App.jsx`. Replace the entire file with:

```jsx
// src/App.jsx
// Office scene container. Subscribes to backend events; OfficeScene renders the room.
import { useEffect, useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Desk from "./Desk.jsx";
import OfficeScene from "./OfficeScene.jsx";
import "./office.css";

const ACTIVE_LIMIT = 8;

export default function App() {
  const [sessions, setSessions] = useState([]);
  const [pinned, setPinned] = useState(true);

  useEffect(() => {
    invoke("get_sessions").then(setSessions).catch(console.error);
    const un = listen("sessions-updated", (e) => setSessions(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  const togglePin = useCallback(() => {
    const next = !pinned;
    setPinned(next);
    invoke("set_pinned", { pinned: next }).catch(console.error);
  }, [pinned]);

  const offline = sessions.filter((s) => s.status === "offline");
  const active = sessions.filter((s) => s.status !== "offline");
  const dense = active.length > ACTIVE_LIMIT;

  return (
    <div className="office" data-tauri-drag-region>
      <header className="office__bar">
        <span className="office__title">Deskmates</span>
        <span className="office__count">
          {active.length} working · {offline.length} off
        </span>
        <button className="office__pin" onClick={togglePin}>
          {pinned ? "📌" : "📍"}
        </button>
      </header>
      <OfficeScene dense={dense} isEmpty={active.length === 0}>
        {active.map((s) => (
          <Desk key={s.id} session={s} dense={dense} />
        ))}
      </OfficeScene>
    </div>
  );
}
```

- [ ] **Step 4: Verify scene renders end-to-end**

Run: `npm run tauri dev`
Expected:
- Top bar: title + count + pin button (unchanged behavior)
- Below bar: wall band (off-white wall tile) with whiteboard + coffee machine + printer along the bottom edge
- Below wall: floor area with desk tiles (grey carpet floor visible between/around tiles)
- Bottom-left corner: potted plant sprite
- Bottom-right corner: water cooler sprite
- Bottom-center: small banana sprite (the Easter egg)
- When no sessions active: "no one's in yet" message in the floor area, decor still visible
- Pin button toggles `set_pinned` (test by clicking — window should still always-on-top toggle)

Stop the dev server when verified.

---

## Task 6: Polish + final visual check

**Files:**
- Modify: `src/office.css` if any sprite size/position needs tweaking
- Modify: `src/Decor.jsx` `SIZES` map if decor dimensions are off

- [ ] **Step 1: Launch dev and inspect each status**

Run: `npm run tauri dev`

Walk through the visual checklist below. For each item that fails, note the file/line/fix; if all pass, skip to Step 2.

- [ ] Running employee sprite: animates hands up/down; sprite centered on chair; not bleeding outside desk tile
- [ ] Waiting employee sprite: animates mouth open/close; question bubble visible above head, bobs gently
- [ ] Idle employee sprite: visible slump pose; Z bubble visible, bobs slowly
- [ ] Desk sprite: visible behind employee, chair tucked under desk edge
- [ ] No visible white box / placeholder around any sprite (means PNG transparency working)
- [ ] Floor tile texture: pattern visible behind desks, no harsh seam between repeats
- [ ] Wall tile: visible behind whiteboard/coffee/printer, no seam
- [ ] Decor sprites: each visible at intended corner, not overlapping with desk grid
- [ ] Banana: visible at bottom center, small but present
- [ ] Dense mode (>8 active sessions): all sprites shrink correctly, no overflow
- [ ] Empty state (zero sessions): "no one's in yet" message visible, decor still rendered

- [ ] **Step 2: Tune sprite sizes/positions if needed**

If any sprite is mis-sized (e.g., source PNG is much larger or smaller than expected and CSS `background-size: contain` produced odd scaling), adjust:

- For desk/chair/employee positions: edit `src/office.css` `.desk__desk`, `.desk__chair`, `.desk__employee` `width`/`height`/`bottom` values
- For decor sizes: edit `SIZES` map in `src/Decor.jsx`
- For floor/wall tile scale: edit `.office` and `.office__wall` `background-size` values

After each adjustment, hot reload should refresh automatically — re-verify the affected item.

- [ ] **Step 3: Final verification — all four statuses simultaneously**

Ensure there is at least one Claude Code session and one Codex session running with different states (one actively typing, one between turns, one idle). The office should show all states distinctly recognizable at a glance. Stop the dev server when verified.

---

## Post-implementation notes

After Task 6 passes, append a short note to the design spec (`docs/superpowers/specs/2026-05-18-deskmates-office-redesign-design.md`) recording:

1. Any sprite size adjustments made (so future asset regenerations can target the right dimensions)
2. Any visual issues that remain unaddressed (e.g., floor tile seam visible — needs regen)
3. Confirmation that the four `out of scope` items from the spec remain out of scope

This is a brief addendum, not a rewrite. 5–10 lines.
