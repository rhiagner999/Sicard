import type { VoiceParticipant, VoiceStatus } from "../lib/voice";
import { Icon } from "./Icon";

interface Props {
  channelName: string;
  status: VoiceStatus;
  participants: VoiceParticipant[];
  muted: boolean;
  deafened: boolean;
  error: string | null;
  onJoin: () => void;
  onLeave: () => void;
  onToggleMute: () => void;
  onToggleDeafen: () => void;
}

export function VoiceStage({
  channelName,
  status,
  participants,
  muted,
  deafened,
  error,
  onJoin,
  onLeave,
  onToggleMute,
  onToggleDeafen,
}: Props) {
  const connected = status === "connected";

  return (
    <section className="voice">
      <header className="voice__header">
        <div>
          <h1 className="voice__title">
            <Icon name="speaker" size={18} />
            {channelName}
          </h1>
          <p className="voice__meta">
            {connected ? `${participants.length} connected · LiveKit` : "Voice channel"}
          </p>
        </div>
        <div className="chat__actions">
          <button type="button" className="button button--ghost">Invite</button>
          <button type="button" className="icon-button" aria-label="Screen share">
            <Icon name="search" size={16} />
          </button>
        </div>
      </header>

      <div className="voice__stage">
        {!connected ? (
          <div className="voice__empty">
            <p>{status === "connecting" ? "Connecting to the voice server…" : "No one is connected yet."}</p>
            {error ? <p className="voice__error">{error}</p> : null}
            <button type="button" className="button button--primary" onClick={onJoin} disabled={status === "connecting"}>
              {status === "connecting" ? "Connecting…" : "Join voice"}
            </button>
          </div>
        ) : (
          <div className="voice__grid">
            {participants.map((participant) => (
              <div key={participant.id} className={`tile${participant.speaking ? " tile--speaking" : ""}`}>
                <span className="tile__mute">{participant.muted ? <Icon name="mic" size={13} /> : null}</span>
                <span className="tile__avatar" style={{ background: participant.local ? "#2FA8C9" : "#5B51D8" }}>
                  {participant.name.slice(0, 1).toUpperCase()}
                </span>
                <span className="tile__name">
                  {participant.name}
                  {participant.local ? <em className="tile__badge">You</em> : null}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>

      <footer className="voice__controls">
        <button type="button" className={`control${muted ? " control--off" : ""}`} onClick={onToggleMute} disabled={!connected}>
          <Icon name="mic" size={18} />
          <span>{muted ? "Unmute" : "Mute"}</span>
        </button>
        <button type="button" className={`control${deafened ? " control--off" : ""}`} onClick={onToggleDeafen} disabled={!connected}>
          <Icon name="headphones" size={18} />
          <span>{deafened ? "Undeafen" : "Deafen"}</span>
        </button>
        <button type="button" className="control" disabled={!connected}>
          <Icon name="gif" size={18} />
          <span>Video</span>
        </button>
        <button type="button" className="control" disabled={!connected}>
          <Icon name="pin" size={18} />
          <span>Screen</span>
        </button>
        <button type="button" className="control control--danger" onClick={onLeave} disabled={!connected}>
          <Icon name="send" size={18} />
          <span>Disconnect</span>
        </button>
      </footer>
    </section>
  );
}
