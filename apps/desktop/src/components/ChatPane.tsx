import { useState } from "react";
import { EmojiPicker, type CustomEmoji } from "./EmojiPicker";
import type { Message } from "../types";
import { Icon } from "./Icon";

interface Props {
  channelName: string;
  topic: string;
  messages: Message[];
  onSend: (content: string) => void;
  /** Opens the thread panel for a message. */
  onOpenThread?: (message: Message) => void;
  /** Runs a search when the user submits the header search box. */
  onSearch?: (query: string) => void;
  /** Opens the notification inbox. */
  onOpenNotifications?: () => void;
  /** Number of unread notifications, shown as a badge. */
  unreadNotifications?: number;
  /** Custom emoji available in this guild. */
  emojis?: CustomEmoji[];
  /** Custom stickers available in this guild. */
  stickers?: CustomEmoji[];
  /** Direct messages address a person instead of a channel. */
  direct?: boolean;
}

export function ChatPane({
  channelName,
  topic,
  messages,
  onSend,
  direct = false,
  onOpenThread,
  onSearch,
  onOpenNotifications,
  unreadNotifications = 0,
  emojis = [],
  stickers = [],
}: Props) {
  const [draft, setDraft] = useState("");
  const [pickerOpen, setPickerOpen] = useState(() => {
    if (typeof window === "undefined") return false;
    return new URLSearchParams(window.location.search).get("picker") === "1";
  });

  function submit() {
    const value = draft.trim();
    if (!value) return;
    onSend(value);
    setDraft("");
  }

  return (
    <section className="chat">
      <header className="chat__header">
        <div>
          <h1 className="chat__title">
            {direct ? "@" : <Icon name="hash" size={20} />}
            {channelName}
          </h1>
          <p className="chat__topic">{topic}</p>
        </div>
        <div className="chat__actions">
          <button type="button" className="icon-button" aria-label="Members">
            <Icon name="members" size={18} />
          </button>
          <label className="search">
            <Icon name="search" size={15} />
            <input
              type="search"
              placeholder="Search"
              aria-label="Search"
              onKeyDown={(event) => {
                if (event.key === "Enter") onSearch?.(event.currentTarget.value);
              }}
            />
          </label>
          <button type="button" className="icon-button icon-button--badge" aria-label="Notifications" onClick={onOpenNotifications}>
            <Icon name="bell" size={18} />
            {unreadNotifications > 0 ? <span className="icon-button__badge">{unreadNotifications}</span> : null}
          </button>
          <button type="button" className="icon-button" aria-label="Pinned messages">
            <Icon name="pin" size={18} />
          </button>
        </div>
      </header>

      <div className="chat__messages">
        {messages.map((message) => (
          <article key={message.id} className="message">
            <span className="avatar" style={{ background: message.color }}>
              {message.author.slice(0, 1)}
            </span>
            <div className="message__body">
              <div className="message__meta">
                <span className="message__author">{message.author}</span>
                {message.role ? <span className={`badge badge--${message.role}`}>{message.role}</span> : null}
                <time className="message__time">{message.time}</time>
              </div>
              {message.content ? <p className="message__text">{message.content}</p> : null}
              {message.attachment ? (
                <div className="attachment">
                  <div className="attachment__icon">FIG</div>
                  <div>
                    <p className="attachment__name">{message.attachment.name}</p>
                    <p className="attachment__meta">{message.attachment.meta}</p>
                  </div>
                  <button type="button" className="icon-button" aria-label="Download">
                    ↓
                  </button>
                </div>
              ) : null}
              {message.code ? <pre className="code">{message.code}</pre> : null}
              {onOpenThread ? (
                <button type="button" className="message__thread" onClick={() => onOpenThread(message)}>
                  <Icon name="hash" size={12} /> Thread
                </button>
              ) : null}
              {message.reactions?.length ? (
                <div className="reactions">
                  {message.reactions.map((reaction) => (
                    <span key={reaction.emoji} className="reaction">
                      {reaction.emoji} {reaction.count}
                    </span>
                  ))}
                </div>
              ) : null}
            </div>
          </article>
        ))}
      </div>

      <div className="chat__footer">
        {pickerOpen ? (
          <EmojiPicker
            emojis={emojis}
            stickers={stickers}
            onPick={(value) => setDraft((current) => `${current}${value}`)}
            onClose={() => setPickerOpen(false)}
          />
        ) : null}
        <p className="typing">
          <span className="typing__dot" /> Elena Rostova is typing…
        </p>
        <form
          className="composer"
          onSubmit={(event) => {
            event.preventDefault();
            submit();
          }}
        >
          <button type="button" className="composer__plus" aria-label="Attach">
            <Icon name="plus" size={18} />
          </button>
          <input
            className="composer__input"
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            placeholder={`Message ${direct ? "@" : "#"}${channelName}`}
            aria-label={`Message ${direct ? "@" : "#"}${channelName}`}
          />
          <button type="button" className="composer__tool" aria-label="GIF">
            <Icon name="gif" size={18} />
          </button>
          <button
            type="button"
            className="composer__tool"
            aria-label="Emoji and stickers"
            onClick={() => setPickerOpen((open) => !open)}
          >
            <Icon name="emoji" size={18} />
          </button>
          <button type="button" className="composer__tool" aria-label="Voice message">
            <Icon name="mic" size={18} />
          </button>
          <button type="submit" className="composer__send" aria-label="Send">
            <Icon name="send" size={18} />
          </button>
        </form>
      </div>
    </section>
  );
}
