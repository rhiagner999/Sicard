import { useState } from "react";
import type { Message } from "../types";

interface Props {
  parent: Message;
  replies: Message[];
  onClose: () => void;
  onReply: (content: string) => void;
}

/** Right-hand thread panel: the parent message, its replies and a reply composer. */
export function ThreadPanel({ parent, replies, onClose, onReply }: Props) {
  const [draft, setDraft] = useState("");

  function submit() {
    const value = draft.trim();
    if (!value) return;
    onReply(value);
    setDraft("");
  }

  return (
    <aside className="thread">
      <header className="thread__header">
        <div>
          <h2 className="thread__title">Thread</h2>
          <p className="thread__subtitle">#{parent.author.toLowerCase().replace(/\s+/g, "-")}</p>
        </div>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close thread">
          ✕
        </button>
      </header>

      <div className="thread__body">
        <article className="message message--parent">
          <span className="avatar" style={{ background: parent.color }}>
            {parent.author.slice(0, 1)}
          </span>
          <div className="message__body">
            <div className="message__meta">
              <span className="message__author">{parent.author}</span>
              <time className="message__time">{parent.time}</time>
            </div>
            <p className="message__text">{parent.content || "(attachment)"}</p>
          </div>
        </article>

        <p className="thread__count">{replies.length} replies</p>

        {replies.map((reply) => (
          <article key={reply.id} className="message message--reply">
            <span className="avatar avatar--sm" style={{ background: reply.color }}>
              {reply.author.slice(0, 1)}
            </span>
            <div className="message__body">
              <div className="message__meta">
                <span className="message__author">{reply.author}</span>
                <time className="message__time">{reply.time}</time>
              </div>
              <p className="message__text">{reply.content}</p>
            </div>
          </article>
        ))}
      </div>

      <form
        className="thread__composer"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <input
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          placeholder="Reply to thread…"
          aria-label="Reply to thread"
        />
        <button type="submit" className="button button--primary">
          Reply
        </button>
      </form>
    </aside>
  );
}
