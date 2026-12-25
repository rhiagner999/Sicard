import { Icon } from "./Icon";

export interface NotificationItem {
  id: string;
  kind: "mention" | "dm" | "friend_request";
  title: string;
  body: string;
  time: string;
  read: boolean;
}

interface Props {
  items: NotificationItem[];
  onClose: () => void;
  onMarkAllRead: () => void;
}

const LABEL: Record<NotificationItem["kind"], string> = {
  mention: "Mention",
  dm: "Direct message",
  friend_request: "Friend request",
};

export function NotificationPopover({ items, onClose, onMarkAllRead }: Props) {
  return (
    <div className="notifications" role="dialog" aria-label="Notifications">
      <header className="notifications__header">
        <h2 className="notifications__title">
          Notifications
          <span className="notifications__badge">{items.filter((item) => !item.read).length}</span>
        </h2>
        <button type="button" className="notifications__action" onClick={onMarkAllRead}>
          Mark all read
        </button>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close notifications">
          ✕
        </button>
      </header>
      <ul className="notifications__list">
        {items.map((item) => (
          <li key={item.id} className={`notification${item.read ? "" : " notification--unread"}`}>
            <span className={`notification__icon notification__icon--${item.kind}`}>
              <Icon name={item.kind === "dm" ? "members" : item.kind === "mention" ? "bell" : "plus"} size={14} />
            </span>
            <div>
              <p className="notification__title">
                {item.title}
                <em className="notification__kind">{LABEL[item.kind]}</em>
              </p>
              <p className="notification__body">{item.body}</p>
            </div>
            <time className="notification__time">{item.time}</time>
          </li>
        ))}
      </ul>
    </div>
  );
}
