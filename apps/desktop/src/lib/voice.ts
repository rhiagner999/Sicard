/**
 * LiveKit voice/video client for Sicard.
 *
 * Flow: the client asks the Sicard API for a join token
 * (`POST /api/v1/channels/{id}/voice/join`), then connects to the self-hosted
 * LiveKit server with that token. The server also tracks presence, so other
 * clients see who is in a channel through `/voice/states` and gateway events.
 */
import { Room, RoomEvent, type RemoteParticipant } from "livekit-client";
import { api } from "./api";

export interface VoiceParticipant {
  id: string;
  name: string;
  muted: boolean;
  speaking: boolean;
  local: boolean;
}

export type VoiceStatus = "idle" | "connecting" | "connected" | "error";

export interface VoiceSession {
  room: Room;
  channelId: string;
  url: string;
}

function describe(participant: RemoteParticipant | { identity: string; name?: string; isMicrophoneEnabled?: boolean }, local = false): VoiceParticipant {
  return {
    id: participant.identity,
    name: participant.name || participant.identity,
    muted: participant.isMicrophoneEnabled === false,
    speaking: false,
    local,
  };
}

/** Connects to a voice channel and returns the live room plus its initial roster. */
export async function connectVoice(channelId: string): Promise<VoiceSession> {
  const grant = await api.voiceToken(channelId);
  const room = new Room({ adaptiveStream: true, dynacast: true });
  await room.connect(grant.url, grant.token);
  return { room, channelId, url: grant.url };
}

export function roster(room: Room): VoiceParticipant[] {
  const local = room.localParticipant ? [describe(room.localParticipant, true)] : [];
  const remote = Array.from(room.remoteParticipants.values()).map((p) => describe(p));
  return [...local, ...remote];
}

export function onRosterChange(room: Room, handler: (participants: VoiceParticipant[]) => void): () => void {
  const update = () => handler(roster(room));
  room.on(RoomEvent.ParticipantConnected, update);
  room.on(RoomEvent.ParticipantDisconnected, update);
  room.on(RoomEvent.TrackMuted, update);
  room.on(RoomEvent.TrackUnmuted, update);
  room.on(RoomEvent.LocalTrackPublished, update);
  room.on(RoomEvent.LocalTrackUnpublished, update);
  return () => {
    room.off(RoomEvent.ParticipantConnected, update);
    room.off(RoomEvent.ParticipantDisconnected, update);
    room.off(RoomEvent.TrackMuted, update);
    room.off(RoomEvent.TrackUnmuted, update);
    room.off(RoomEvent.LocalTrackPublished, update);
    room.off(RoomEvent.LocalTrackUnpublished, update);
  };
}

export async function setMicrophone(room: Room, enabled: boolean): Promise<void> {
  await room.localParticipant.setMicrophoneEnabled(enabled);
}

export async function disconnectVoice(room: Room): Promise<void> {
  await room.disconnect();
}
