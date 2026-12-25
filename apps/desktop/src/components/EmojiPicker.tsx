import { useState } from "react";

export interface CustomEmoji {
  id: string;
  name: string;
  imageUrl: string;
}

interface Props {
  emojis: CustomEmoji[];
  stickers: CustomEmoji[];
  onPick: (value: string) => void;
  onClose: () => void;
}

const STANDARD = ["😀", "😂", "🥳", "👍", "🔥", "❤️", "🎉", "🚀", "👀", "✅", "❌", "🤝"];

/** Emoji and sticker picker for the composer. */
export function EmojiPicker({ emojis, stickers, onPick, onClose }: Props) {
  const [tab, setTab] = useState<"emoji" | "stickers">("emoji");

  return (
    <div className="picker" role="dialog" aria-label="Emoji and stickers">
      <header className="picker__header">
        <button
          type="button"
          className={`picker__tab${tab === "emoji" ? " picker__tab--active" : ""}`}
          onClick={() => setTab("emoji")}
        >
          Emoji
        </button>
        <button
          type="button"
          className={`picker__tab${tab === "stickers" ? " picker__tab--active" : ""}`}
          onClick={() => setTab("stickers")}
        >
          Stickers
        </button>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close picker">
          ✕
        </button>
      </header>

      {tab === "emoji" ? (
        <div className="picker__body">
          <p className="picker__group">Custom — {emojis.length}</p>
          <div className="picker__grid">
            {emojis.map((emoji) => (
              <button
                key={emoji.id}
                type="button"
                className="picker__cell"
                title={`:${emoji.name}:`}
                onClick={() => onPick(`:${emoji.name}: `)}
              >
                <img src={emoji.imageUrl} alt={emoji.name} />
              </button>
            ))}
          </div>
          <p className="picker__group">Standard</p>
          <div className="picker__grid">
            {STANDARD.map((emoji) => (
              <button key={emoji} type="button" className="picker__cell" onClick={() => onPick(emoji)}>
                {emoji}
              </button>
            ))}
          </div>
        </div>
      ) : (
        <div className="picker__body">
          <p className="picker__group">Stickers — {stickers.length}</p>
          <div className="picker__grid picker__grid--stickers">
            {stickers.map((sticker) => (
              <button
                key={sticker.id}
                type="button"
                className="picker__cell picker__cell--sticker"
                title={sticker.name}
                onClick={() => onPick(`[${sticker.name}] `)}
              >
                <img src={sticker.imageUrl} alt={sticker.name} />
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
