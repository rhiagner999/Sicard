import type { Message } from "../types";
import { Icon } from "./Icon";

export interface SearchHit {
  channel: string;
  message: Message;
}

interface Props {
  query: string;
  results: SearchHit[];
  onClose: () => void;
  onQueryChange: (value: string) => void;
}

/** Full-width search results, grouped by channel, in the established design language. */
export function SearchPanel({ query, results, onClose, onQueryChange }: Props) {
  const grouped = results.reduce<Record<string, SearchHit[]>>((acc, hit) => {
    acc[hit.channel] = [...(acc[hit.channel] ?? []), hit];
    return acc;
  }, {});

  return (
    <section className="search-panel">
      <header className="search-panel__header">
        <h1 className="search-panel__title">Search results</h1>
        <label className="search search--panel">
          <Icon name="search" size={15} />
          <input
            autoFocus
            type="search"
            value={query}
            placeholder="Search messages, people, channels"
            aria-label="Search messages"
            onChange={(event) => onQueryChange(event.target.value)}
          />
        </label>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close search">
          ✕
        </button>
      </header>

      <div className="search-panel__filters">
        <span className="chip chip--active">All channels</span>
        <span className="chip">This server</span>
        <span className="chip">From anyone</span>
        <span className="search-panel__count">{results.length} results</span>
      </div>

      <div className="search-panel__body">
        {results.length === 0 ? (
          <p className="search-panel__empty">No messages match “{query}”.</p>
        ) : (
          Object.entries(grouped).map(([channel, hits]) => (
            <section key={channel} className="search-group">
              <h2 className="search-group__title">
                <Icon name="hash" size={14} /> {channel}
              </h2>
              {hits.map((hit) => (
                <article key={hit.message.id} className="search-hit">
                  <span className="avatar avatar--xs" style={{ background: hit.message.color }}>
                    {hit.message.author.slice(0, 1)}
                  </span>
                  <div>
                    <p className="search-hit__meta">
                      <strong>{hit.message.author}</strong>
                      <time>{hit.message.time}</time>
                    </p>
                    <p className="search-hit__text">{hit.message.content}</p>
                  </div>
                  <button type="button" className="button button--ghost search-hit__jump">
                    Jump
                  </button>
                </article>
              ))}
            </section>
          ))
        )}
      </div>
    </section>
  );
}
