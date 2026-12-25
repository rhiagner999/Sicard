import type { Channel } from "../types";
import { Icon } from "./Icon";

interface Props {
  workspace: string;
  channels: Channel[];
  voiceChannels: Channel[];
  activeChannel: string;
  activeVoiceChannel?: string | null;
  onSelect: (id: string) => void;
  onSelectVoice?: (id: string) => void;
}

export function ChannelSidebar({
  workspace,
  channels,
  voiceChannels,
  activeChannel,
  activeVoiceChannel,
  onSelect,
  onSelectVoice,
}: Props) {
  return (
    <aside className="sidebar">
      <header className="sidebar__header">
        <span className="sidebar__workspace">{workspace}</span>
        <Icon name="chevron" size={16} />
        <span className="sidebar__spacer" />
        <button type="button" className="icon-button" aria-label="Server settings">
          <Icon name="gear" size={16} />
        </button>
      </header>

      <div className="sidebar__scroll">
        <section className="sidebar__section">
          <div className="sidebar__section-title">
            <span>TEXT CHANNELS</span>
            <button type="button" className="icon-button" aria-label="Add text channel">
              <Icon name="plus" size={14} />
            </button>
          </div>
          {channels.map((channel) => (
            <button
              key={channel.id}
              type="button"
              className={`sidebar__channel${channel.id === activeChannel ? " sidebar__channel--active" : ""}`}
              onClick={() => onSelect(channel.id)}
            >
              <Icon name="hash" size={15} />
              <span>{channel.name}</span>
              {channel.unread ? <em className="sidebar__unread">{channel.unread}</em> : null}
            </button>
          ))}
        </section>

        <section className="sidebar__section">
          <div className="sidebar__section-title">
            <span>VOICE CHANNELS</span>
            <button type="button" className="icon-button" aria-label="Add voice channel">
              <Icon name="plus" size={14} />
            </button>
          </div>
          {voiceChannels.map((channel) => (
            <button
              key={channel.id}
              type="button"
              className={`sidebar__channel${channel.id === activeVoiceChannel ? " sidebar__channel--active" : ""}`}
              onClick={() => onSelectVoice?.(channel.id)}
            >
              <Icon name="speaker" size={15} />
              <span>{channel.name}</span>
            </button>
          ))}
        </section>
      </div>

      <footer className="sidebar__user">
        <span className="avatar avatar--sm" style={{ background: "#2FA8C9" }}>
          A
        </span>
        <span className="sidebar__username">alex_dev</span>
        <button type="button" className="icon-button" aria-label="Mute">
          <Icon name="mic" size={15} />
        </button>
        <button type="button" className="icon-button" aria-label="Deafen">
          <Icon name="headphones" size={15} />
        </button>
        <button type="button" className="icon-button" aria-label="User settings">
          <Icon name="gear" size={15} />
        </button>
      </footer>
    </aside>
  );
}
