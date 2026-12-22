import { Storage } from 'expo-sqlite/kv-store';

import { postReport } from './postReport';

const STORAGE_KEY = 'reports.pending.v1';

export type PendingReport = {
  id: string;
  text: string;
  createdAt: number;
};

// Every read-modify-write of the stored queue runs one at a time.
let queueLock: Promise<unknown> = Promise.resolve();

function withQueueLock<T>(task: () => Promise<T>): Promise<T> {
  const result = queueLock.then(task);
  queueLock = result.catch(() => undefined);
  return result;
}

async function readQueue(): Promise<PendingReport[]> {
  const raw = await Storage.getItem(STORAGE_KEY);
  if (!raw) return [];

  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as PendingReport[]) : [];
  } catch {
    return [];
  }
}

async function writeQueue(queue: PendingReport[]): Promise<void> {
  await Storage.setItem(STORAGE_KEY, JSON.stringify(queue));
}

function createId(): string {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

/** Returns every report that has not been confirmed by the server yet, oldest first. */
export function loadReports(): Promise<PendingReport[]> {
  return withQueueLock(readQueue);
}

/** Saves a report to disk. It stays there until the server confirms it. */
export function addReport(text: string): Promise<PendingReport[]> {
  return withQueueLock(async () => {
    const queue = await readQueue();
    queue.push({ id: createId(), text, createdAt: Date.now() });
    await writeQueue(queue);
    return queue;
  });
}

async function removeReport(id: string): Promise<void> {
  await withQueueLock(async () => {
    const queue = await readQueue();
    await writeQueue(queue.filter((report) => report.id !== id));
  });
}

async function sendPending(): Promise<PendingReport[]> {
  const snapshot = await loadReports();

  for (const report of snapshot) {
    try {
      await postReport(report.text);
    } catch {
      // Offline or server unavailable: keep this report and the rest, in order, for the next attempt.
      break;
    }
    await removeReport(report.id);
  }

  return loadReports();
}

let activeFlush: Promise<PendingReport[]> | null = null;
let flushRequestedDuringRun = false;

/**
 * Tries to send every queued report. Only one run is active at a time; a call made while
 * a run is in progress triggers one more pass afterwards, so new reports are not left behind.
 */
export function flushReports(): Promise<PendingReport[]> {
  if (activeFlush) {
    flushRequestedDuringRun = true;
    return activeFlush;
  }

  activeFlush = (async () => {
    let result: PendingReport[] = [];
    do {
      flushRequestedDuringRun = false;
      result = await sendPending();
    } while (flushRequestedDuringRun);
    return result;
  })().finally(() => {
    activeFlush = null;
  });

  return activeFlush;
}
