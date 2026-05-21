// src/App.tsx
// Deskmates minimal shell — just renders the office scene from Pixel Agents.
// No editor UI, modals, toolbars. Edit-mode is wired off; only viewing.
// Adds a transparent top drag handle + always-on-top pin toggle (Tauri only).
import { useCallback, useEffect, useRef, useState } from 'react';

import { OfficeCanvas } from './office/components/OfficeCanvas.js';
import { ToolOverlay } from './office/components/ToolOverlay.js';
import { EditorState } from './office/editor/editorState.js';
import { OfficeState } from './office/engine/officeState.js';
import { useExtensionMessages } from './hooks/useExtensionMessages.js';
import { isBrowserRuntime } from './runtime.js';
import type { OfficeLayout } from './office/types.js';

const officeStateRef = { current: null as OfficeState | null };
const editorState = new EditorState();

function getOfficeState(): OfficeState {
  if (!officeStateRef.current) {
    officeStateRef.current = new OfficeState();
  }
  return officeStateRef.current;
}

const isTauri = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

function App() {
  const [pinned, setPinned] = useState(true);

  useEffect(() => {
    if (isBrowserRuntime) {
      void import('./browserMock.js').then(async ({ dispatchMockMessages }) => {
        dispatchMockMessages();
        if ('__TAURI_INTERNALS__' in window) {
          const { initDeskmatesAdapter } = await import('./deskmatesAdapter.js');
          await initDeskmatesAdapter();
        }
      });
    }
  }, []);

  const togglePin = useCallback(async () => {
    const next = !pinned;
    setPinned(next);
    if (isTauri()) {
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        await invoke('set_pinned', { pinned: next });
      } catch (err) {
        console.error('[App] set_pinned failed', err);
      }
    }
  }, [pinned]);

  const moveToCorner = useCallback(async (corner: 'tl' | 'tr' | 'bl' | 'br') => {
    if (!isTauri()) return;
    try {
      const { getCurrentWindow, currentMonitor, PhysicalPosition } = await import(
        '@tauri-apps/api/window'
      );
      const w = getCurrentWindow();
      const monitor = await currentMonitor();
      if (!monitor) {
        console.error('[App] no current monitor');
        return;
      }
      const winSize = await w.outerSize();
      const margin = 20;
      const mPos = monitor.position;
      const mSize = monitor.size;
      let x = mPos.x + margin;
      let y = mPos.y + margin;
      if (corner === 'tr' || corner === 'br') {
        x = mPos.x + mSize.width - winSize.width - margin;
      }
      if (corner === 'bl' || corner === 'br') {
        y = mPos.y + mSize.height - winSize.height - margin;
      }
      console.log('[App] moveToCorner', corner, 'target', x, y);
      await w.setPosition(new PhysicalPosition(x, y));
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      console.error('[App] moveToCorner failed:', msg, err);
    }
  }, []);

  // No-op edit dirty check — we never enter edit mode
  const isEditDirty = useCallback(() => false, []);

  // Edit mode tracking (always false but useExtensionMessages may read setter)
  const [lastSavedLayout] = useState<OfficeLayout | null>(null);
  const setLastSavedLayout = useCallback((_v: OfficeLayout) => {
    void _v;
  }, []);

  const { agents, agentTools, subagentCharacters, layoutReady } = useExtensionMessages(
    getOfficeState,
    setLastSavedLayout,
    isEditDirty,
  );
  void lastSavedLayout;

  const containerRef = useRef<HTMLDivElement>(null);
  const panRef = useRef({ x: 0, y: 0 });
  const [zoom] = useState(2);
  const lockedZoom = useCallback((_z: number) => {
    void _z;
  }, []);

  const handleClick = useCallback((_agentId: number) => {
    void _agentId;
  }, []);

  const noop = useCallback(() => {}, []);
  const noopCol = useCallback((_col: number, _row: number) => {
    void _col;
    void _row;
  }, []);
  const noopDrag = useCallback((_uid: string, _c: number, _r: number) => {
    void _uid;
    void _c;
    void _r;
  }, []);

  // When an agent goes idle, move them to a free lounge/reading seat (cols 17-22).
  // When they go back to active, restore their original desk seat.
  const seatBackup = useRef<Map<number, string>>(new Map());
  useEffect(() => {
    const findFreeLoungeSeat = (): string | null => {
      const os = getOfficeState();
      for (const [uid, seat] of os.seats) {
        if (!seat.assigned && seat.seatCol >= 17 && seat.seatCol <= 22) {
          return uid;
        }
      }
      return null;
    };
    const handler = (e: MessageEvent) => {
      const msg = e.data as { type?: string; id?: number; status?: string } | undefined;
      if (!msg || msg.type !== 'agentStatus') return;
      const id = msg.id;
      if (typeof id !== 'number') return;
      const os = getOfficeState();
      const ch = os.characters.get(id);
      if (!ch) return;

      if (msg.status === 'idle') {
        const currentIsLounge = ch.seatId
          ? (os.seats.get(ch.seatId)?.seatCol ?? 0) >= 17
          : false;
        if (currentIsLounge) return; // already in lounge
        if (ch.seatId && !seatBackup.current.has(id)) {
          seatBackup.current.set(id, ch.seatId);
        }
        const lounge = findFreeLoungeSeat();
        if (lounge) os.reassignSeat(id, lounge);
      } else if (msg.status === 'active') {
        const original = seatBackup.current.get(id);
        if (!original) return;
        const seat = os.seats.get(original);
        if (seat && !seat.assigned) {
          os.reassignSeat(id, original);
        }
        seatBackup.current.delete(id);
      }
    };
    window.addEventListener('message', handler);
    return () => window.removeEventListener('message', handler);
  }, []);

  // Block touchpad/mouse-wheel pan + zoom — the viewer is a fixed-size widget.
  // Attach at window with capture:true so we run BEFORE React's root listener.
  // Also pin panRef.current via defineProperty so any stray writes are ignored.
  useEffect(() => {
    const ZERO = { x: 0, y: 0 };
    Object.defineProperty(panRef, 'current', {
      get: () => ZERO,
      set: () => {},
      configurable: true,
    });
    const block = (e: Event) => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    window.addEventListener('wheel', block, { passive: false, capture: true });
    window.addEventListener('touchmove', block, { passive: false, capture: true });
    return () => {
      window.removeEventListener('wheel', block, { capture: true } as AddEventListenerOptions);
      window.removeEventListener('touchmove', block, { capture: true } as AddEventListenerOptions);
    };
  }, []);

  if (!layoutReady) {
    return <div className="w-full h-full flex items-center justify-center">Loading…</div>;
  }

  const officeState = getOfficeState();

  return (
    <div
      ref={containerRef}
      className="w-full h-full relative overflow-hidden"
      style={{
        touchAction: 'none',
        overscrollBehavior: 'none',
        // Chunky pixel-art frame: 4-layer inset border + chamfered corners
        boxShadow: [
          'inset 0 0 0 1px #0a0a14',
          'inset 0 0 0 3px #b0b8d8',
          'inset 0 0 0 4px #0a0a14',
          'inset 0 0 0 6px #4a4a6a',
          'inset 0 0 0 7px #0a0a14',
        ].join(', '),
        clipPath:
          'polygon(' +
          '5px 0%, calc(100% - 5px) 0%, ' +
          '100% 5px, 100% calc(100% - 5px), ' +
          'calc(100% - 5px) 100%, 5px 100%, ' +
          '0% calc(100% - 5px), 0% 5px' +
          ')',
      }}
    >
      <OfficeCanvas
        officeState={officeState}
        onClick={handleClick}
        isEditMode={false}
        editorState={editorState}
        onEditorTileAction={noopCol}
        onEditorEraseAction={noopCol}
        onEditorSelectionChange={noop}
        onDeleteSelected={noop}
        onRotateSelected={noop}
        onDragMove={noopDrag}
        editorTick={0}
        zoom={zoom}
        onZoomChange={lockedZoom}
        panRef={panRef}
      />
      <ToolOverlay
        officeState={officeState}
        agents={agents}
        agentTools={agentTools}
        subagentCharacters={subagentCharacters}
        containerRef={containerRef}
        zoom={zoom}
        panRef={panRef}
        alwaysShowOverlay={true}
      />

      {/* Top drag handle — invisible strip across the top wall band; lets the
          user move the window. Pixel-art aesthetic preserved (no visible bar).
          Uses both data-tauri-drag-region (Tauri's hint) and -webkit-app-region
          (the underlying WKWebView mechanism) for max compatibility. */}
      <div
        data-tauri-drag-region
        style={{
          position: 'absolute',
          top: 0,
          left: 0,
          right: 0,
          height: 32,
          zIndex: 50,
          cursor: 'grab',
          // @ts-expect-error -webkit-app-region is non-standard but supported by WKWebView
          WebkitAppRegion: 'drag',
        }}
      />

      {/* Window controls — corner-position buttons + always-on-top toggle */}
      <div
        style={{
          position: 'absolute',
          top: 10,
          right: 10,
          zIndex: 60,
          display: 'flex',
          gap: 2,
          // @ts-expect-error escape from drag region so buttons receive clicks
          WebkitAppRegion: 'no-drag',
        }}
      >
        {(['tl', 'tr', 'bl', 'br'] as const).map((c) => (
          <button
            key={c}
            onClick={() => moveToCorner(c)}
            title={`Move window to ${ { tl: 'top-left', tr: 'top-right', bl: 'bottom-left', br: 'bottom-right' }[c] }`}
            style={{
              width: 28,
              height: 28,
              background: 'rgba(0,0,0,0.7)',
              border: '1px solid rgba(255,255,255,0.3)',
              borderRadius: 4,
              cursor: 'pointer',
              color: '#fff',
              fontSize: 16,
              fontWeight: 'bold',
              lineHeight: 1,
              padding: 0,
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              fontFamily: 'system-ui, -apple-system, sans-serif',
            }}
          >
            <span style={{ display: 'block', transform: 'translateY(-1px)' }}>
              {{ tl: '↖', tr: '↗', bl: '↙', br: '↘' }[c]}
            </span>
          </button>
        ))}
        <button
          onClick={togglePin}
          title={pinned ? 'Click to unpin (allow other windows on top)' : 'Click to pin on top'}
          style={{
            width: 28,
            height: 28,
            background: 'rgba(0,0,0,0.45)',
            border: '1px solid rgba(255,255,255,0.15)',
            borderRadius: 4,
            cursor: 'pointer',
            color: '#fff',
            fontSize: 12,
            lineHeight: '20px',
            padding: 0,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          {pinned ? '📌' : '📍'}
        </button>
      </div>
    </div>
  );
}

export default App;
