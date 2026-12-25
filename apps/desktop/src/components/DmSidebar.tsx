import type { Member } from "../types";
import { Icon } from "./Icon";

interface Props {
  friends: Member[];
  activeDm: string | null;
  onSelect: (id: string) => void;
}

export function DmSidebar({ friends, activeDm, onSelect }: Props) {
  return (
    <aside className="sidebar sidebar--dm">
      <header className="sidebar__header">
        <span className="sidebar__workspace">Direct Messages</span>
        <span className="sidebar__spacer" />
        <button type="button" className="icon-button" aria-label="New message">
          <Icon name="plus" size={16} />
        </button>
      </header>
      <div className="sidebar__scroll">
        <label className="search search--wide">
          <Icon name="search" size={15} />
          <input type="search" placeholder="Find a conversation" aria-label="Find a conversation" />
        </label>
        <p className="sidebar__section-title">FRIENDS — {friends.length}</p>
        {friends.map((friend) => (
          <button
            key={friend.id}
            type="button"
            className={`dm${friend.id === activeDm ? " dm--active" : ""}`}
            onClick={() => onSelect(friend.id)}
          >
            <span className="avatar avatar--xs" style={{ background: friend.color }}>
              {friend.name.slice(0, 1)}
              <i className={`dot dot--${friend.status}`} />
            </span>
            <span className="dm__name">{friend.name}</span>
            {friend.status === "online" ? <span className="dm__presence">online</span> : null}
          </button>
        ))}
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
