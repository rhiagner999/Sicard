import type { Server } from "../types";
import { Icon } from "./Icon";

interface Props {
  servers: Server[];
  onSelect: (id: string) => void;
  onOpenDms: () => void;
  dmsActive: boolean;
  onOpenSettings: () => void;
}

export function ServerRail({ servers, onSelect, onOpenDms, dmsActive, onOpenSettings }: Props) {
  return (
    <nav className="rail" aria-label="Servers">
      <button
        type="button"
        className={`rail__item rail__item--dms${dmsActive ? " rail__item--active" : ""}`}
        onClick={onOpenDms}
        aria-label="Direct messages"
      >
        <Icon name="members" size={20} />
      </button>
      {servers.map((server) => (
        <button
          key={server.id}
          type="button"
          className={`rail__item${server.active ? " rail__item--active" : ""}`}
          style={{ background: server.gradient }}
          onClick={() => onSelect(server.id)}
          aria-label={server.label}
        >
          {server.label}
          {server.unread ? <span className="rail__badge" /> : null}
        </button>
      ))}
      <button type="button" className="rail__item rail__item--add" aria-label="Add server">
        <Icon name="plus" size={20} />
      </button>
      <button type="button" className="rail__item rail__item--gear" aria-label="Settings" onClick={onOpenSettings}>
        <Icon name="gear" size={18} />
      </button>
    </nav>
  );
}
