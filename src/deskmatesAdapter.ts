// src/deskmatesAdapter.ts
// Bridges the Deskmates Rust backend (`sessions-updated` Tauri event)
// to the Pixel Agents webview message contract (window `message` events).
//
// Translation:
//   Rust SessionView[] → diff against last snapshot → emit
//     agentCreated / agentClosed / agentStatus
//
// Status mapping:
//   Rust "running" → Pixel Agents "active"
//   Rust "waiting" → "waiting"
//   Rust "idle"    → "idle"
//   Rust "offline" → drop from scene (don't render)

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

type RustStatus = 'running' | 'waiting' | 'idle' | 'offline';
type PixelStatus = 'active' | 'waiting' | 'idle' | 'offline';

interface SessionView {
  id: string;
  agent: 'claude-code' | 'codex';
  project: string;
  status: RustStatus;
  age_sec: number;
  proc_running: boolean;
  usage: {
    input?: number;
    output?: number;
    cache_read?: number;
    cache_write?: number;
  };
}

// Stable numeric ids for the engine (which expects number agent ids)
const idMap = new Map<string, number>();
let nextId = 1;
const lastIds = new Set<number>();
const lastStatus = new Map<number, PixelStatus>();

function getNumericId(sessionId: string): number {
  let id = idMap.get(sessionId);
  if (id !== undefined) return id;
  id = nextId++;
  idMap.set(sessionId, id);
  return id;
}

function statusToPixel(s: RustStatus): PixelStatus {
  switch (s) {
    case 'running':
      return 'active';
    case 'waiting':
      return 'waiting';
    case 'idle':
      return 'idle';
    default:
      return 'offline';
  }
}

function dispatch(data: unknown): void {
  window.dispatchEvent(new MessageEvent('message', { data }));
}

function reconcile(sessions: SessionView[]): void {
  const active = sessions.filter((s) => s.status !== 'offline');
  const currentIds = new Set<number>();

  for (const s of active) {
    const id = getNumericId(s.id);
    currentIds.add(id);

    if (!lastIds.has(id)) {
      dispatch({
        type: 'agentCreated',
        id,
        folderName: s.project,
        agentKind: s.agent,
      });
      lastIds.add(id);
    }

    const status = statusToPixel(s.status);
    const prev = lastStatus.get(id);
    if (prev !== status) {
      dispatch({ type: 'agentStatus', id, status });
      lastStatus.set(id, status);
    }

    // Token usage (optional but cheap)
    const u = s.usage;
    if (u && (u.input || u.output || u.cache_read || u.cache_write)) {
      const inputTokens = (u.input ?? 0) + (u.cache_read ?? 0);
      const outputTokens = (u.output ?? 0) + (u.cache_write ?? 0);
      dispatch({
        type: 'agentTokenUsage',
        id,
        inputTokens,
        outputTokens,
      });
    }
  }

  // Remove agents no longer present
  for (const id of Array.from(lastIds)) {
    if (!currentIds.has(id)) {
      dispatch({ type: 'agentClosed', id });
      lastIds.delete(id);
      lastStatus.delete(id);
    }
  }
}

export async function initDeskmatesAdapter(): Promise<void> {
  try {
    const initial = await invoke<SessionView[]>('get_sessions');
    reconcile(initial);
  } catch (err) {
    console.error('[deskmatesAdapter] initial get_sessions failed', err);
  }

  await listen<SessionView[]>('sessions-updated', (event) => {
    reconcile(event.payload);
  });

  console.log('[deskmatesAdapter] active — bridging Rust → Pixel Agents');
}
