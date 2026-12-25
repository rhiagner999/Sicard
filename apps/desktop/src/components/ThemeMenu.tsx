export type Theme = "midnight" | "slate" | "daylight";

interface Props {
  theme: Theme;
  onChange: (theme: Theme) => void;
  onClose: () => void;
}

const THEMES: { id: Theme; label: string; swatch: string }[] = [
  { id: "midnight", label: "Midnight", swatch: "linear-gradient(135deg,#0b0b10,#5b51d8)" },
  { id: "slate", label: "Slate", swatch: "linear-gradient(135deg,#1c1f26,#3f6f8f)" },
  { id: "daylight", label: "Daylight", swatch: "linear-gradient(135deg,#f4f5f9,#5b51d8)" },
];

/** Theme picker shown from the rail gear button. */
export function ThemeMenu({ theme, onChange, onClose }: Props) {
  return (
    <div className="theme-menu" role="dialog" aria-label="Appearance">
      <header className="theme-menu__header">
        <h2>Appearance</h2>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close appearance">
          ✕
        </button>
      </header>
      {THEMES.map((option) => (
        <button
          key={option.id}
          type="button"
          className={`theme-option${option.id === theme ? " theme-option--active" : ""}`}
          onClick={() => onChange(option.id)}
        >
          <span className="theme-option__swatch" style={{ background: option.swatch }} />
          {option.label}
          {option.id === theme ? <span className="theme-option__check">✓</span> : null}
        </button>
      ))}
    </div>
  );
}
