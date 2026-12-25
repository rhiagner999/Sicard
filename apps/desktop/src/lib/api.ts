/**
 * Thin client for the Sicard API. The base URL can be overridden at build time
 * with VITE_SICARD_API; the client falls back to mock data when the API is not
 * reachable, so the UI stays usable while the backend is being built.
 */
const BASE = (import.meta.env.VITE_SICARD_API as string | undefined) ?? "http://127.0.0.1:8080";

export interface ApiUser {
  id: string;
  username: string;
  display_name: string;
}

export interface ApiMessage {
  id: string;
  channel_id: string;
  author_id: string;
  author_name: string;
  content: string;
  created_at: string;
}

let token: string | null = null;

export function setToken(value: string | null) {
  token = value;
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers: Record<string, string> = { "content-type": "application/json" };
  if (token) headers.authorization = `Bearer ${token}`;
  const res = await fetch(`${BASE}${path}`, { ...init, headers });
  if (!res.ok) throw new Error(`${init.method ?? "GET"} ${path} failed: ${res.status}`);
  return (await res.json()) as T;
}

export const api = {
  health: () => request<{ status: string; backend: string }>("/health"),

  async register(username: string, displayName: string, password: string) {
    const res = await request<{ token: string; user: ApiUser }>("/api/v1/auth/register", {
      method: "POST",
      body: JSON.stringify({ username, display_name: displayName, password }),
    });
    setToken(res.token);
    return res;
  },

  async login(username: string, password: string) {
    const res = await request<{ token: string; user: ApiUser }>("/api/v1/auth/login", {
      method: "POST",
      body: JSON.stringify({ username, password }),
    });
    setToken(res.token);
    return res;
  },

  me: () => request<ApiUser>("/api/v1/users/@me"),

  listMessages: (channelId: string, limit = 50) =>
    request<ApiMessage[]>(`/api/v1/channels/${channelId}/messages?limit=${limit}`),

  postMessage: (channelId: string, content: string) =>
    request<ApiMessage>(`/api/v1/channels/${channelId}/messages`, {
      method: "POST",
      body: JSON.stringify({ content }),
    }),

  /** Joins a voice channel: records presence and returns a LiveKit url + token. */
  voiceToken: (channelId: string) =>
    request<{ url: string; token: string; room: string }>(
      `/api/v1/channels/${channelId}/voice/join`,
      { method: "POST" },
    ),

  /** Leaves a voice channel (clears server-side presence). */
  voiceLeave: (channelId: string) =>
    request<null>(`/api/v1/channels/${channelId}/voice/leave`, { method: "POST" }),
};

export const apiBaseUrl = BASE;
