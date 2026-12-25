/**
 * Voice / video seam. LiveKit is the chosen media layer (self-hosted, Apache 2.0);
 * the client asks the Sicard API for a join token and hands it to the LiveKit
 * client SDK. The SDK is wired in later, so this module only describes the seam.
 */
import { api } from "./api";

export interface VoiceSession {
  room: string;
  url: string;
  token: string;
}

export async function joinVoiceChannel(channelId: string): Promise<VoiceSession> {
  const grant = await api.voiceToken(channelId);
  // TODO: pass grant.url + grant.token to livekit-client:
  //   const room = new Room(); await room.connect(grant.url, grant.token);
  return { room: grant.room, url: grant.url, token: grant.token };
}

export async function leaveVoiceChannel(): Promise<void> {
  // TODO: room.disconnect() once the LiveKit client is wired in.
}
