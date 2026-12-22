import { useCallback, useEffect, useState } from 'react';
import { AppState } from 'react-native';
import { useNetworkState } from 'expo-network';

import { addReport, flushReports, loadReports, type PendingReport } from '../lib/reportQueue';

// While reports are waiting, try again this often (e.g. when the signal is weak but reachable).
const RETRY_INTERVAL_MS = 30_000;

export function useReportQueue() {
  // null until the stored queue has been read from disk.
  const [pending, setPending] = useState<PendingReport[] | null>(null);
  const network = useNetworkState();

  // Unknown connectivity counts as possibly online; a failed attempt just keeps the reports queued.
  const online = network.isConnected !== false && network.isInternetReachable !== false;

  const flush = useCallback(async () => {
    try {
      setPending(await flushReports());
    } catch {
      // Storage problem: the reports are still on disk, so the next trigger will try again.
    }
  }, []);

  // Read what was saved before (possibly before the app was closed), then try to send it.
  useEffect(() => {
    loadReports()
      .then(setPending)
      .catch(() => setPending([]))
      .finally(() => {
        void flush();
      });
  }, [flush]);

  // Send as soon as the phone reports a connection.
  useEffect(() => {
    if (!online) return;
    flushReports()
      .then(setPending)
      .catch(() => undefined);
  }, [online]);

  // Send when the app comes back to the foreground.
  useEffect(() => {
    const subscription = AppState.addEventListener('change', (state) => {
      if (state === 'active') void flush();
    });
    return () => subscription.remove();
  }, [flush]);

  const pendingCount = pending === null ? null : pending.length;
  const hasPending = pendingCount !== null && pendingCount > 0;

  // Keep retrying while anything is waiting.
  useEffect(() => {
    if (!hasPending) return;
    const interval = setInterval(() => void flush(), RETRY_INTERVAL_MS);
    return () => clearInterval(interval);
  }, [hasPending, flush]);

  const send = useCallback(
    async (text: string) => {
      // Throws if the report could not be saved, so the caller keeps the text.
      const queue = await addReport(text);
      setPending(queue);
      void flush();
    },
    [flush],
  );

  return { pendingCount, send };
}
