export const LOGIN_URL = 'https://api.example.com/login';

export type Session = {
  name: string;
  token: string;
};

export type LoginResult =
  | { ok: true; session: Session }
  | { ok: false; reason: 'wrong-credentials' | 'failed' };

function isSession(value: unknown): value is Session {
  if (typeof value !== 'object' || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return typeof candidate.name === 'string' && typeof candidate.token === 'string';
}

export async function login(email: string, password: string): Promise<LoginResult> {
  let response: Response;
  try {
    response = await fetch(LOGIN_URL, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json',
      },
      body: JSON.stringify({ email, password }),
    });
  } catch {
    // No connection or the request could not be made.
    return { ok: false, reason: 'failed' };
  }

  if (response.status === 401) {
    return { ok: false, reason: 'wrong-credentials' };
  }

  if (response.status !== 200) {
    return { ok: false, reason: 'failed' };
  }

  let data: unknown;
  try {
    data = await response.json();
  } catch {
    return { ok: false, reason: 'failed' };
  }

  if (!isSession(data)) {
    return { ok: false, reason: 'failed' };
  }

  return { ok: true, session: { name: data.name, token: data.token } };
}
