export const REPORTS_URL = 'https://api.example.com/reports';

const REQUEST_TIMEOUT_MS = 15_000;

/**
 * Uploads one report. Resolves only when the server answered with a 2xx status.
 * Throws on network errors, timeouts and non-2xx responses so callers keep the report queued.
 */
export async function postReport(text: string): Promise<void> {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);

  try {
    const response = await fetch(REPORTS_URL, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ text }),
      signal: controller.signal,
    });

    if (!response.ok) {
      throw new Error(`Report upload failed with status ${response.status}`);
    }
  } finally {
    clearTimeout(timeout);
  }
}
