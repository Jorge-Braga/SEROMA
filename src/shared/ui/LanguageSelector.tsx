import { useEffect, useRef, useState } from 'react';
import { ChevronDown } from 'lucide-react';
import { LanguageCode, LANGUAGES } from '../i18n/translations';

interface LanguageSelectorProps {
  value: LanguageCode;
  onChange: (next: LanguageCode) => void;
}

/** Seletor de idioma minimalista puramente textual (sem bandeirinhas — DEC-04). */
export function LanguageSelector({ value, onChange }: LanguageSelectorProps) {
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement | null>(null);

  const current = LANGUAGES.find((l) => l.code === value) ?? LANGUAGES[0];

  useEffect(() => {
    const onOutsideClick = (event: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    window.addEventListener('mousedown', onOutsideClick);
    return () => window.removeEventListener('mousedown', onOutsideClick);
  }, []);

  return (
    <div className="seroma-lang-selector" ref={wrapRef}>
      <button
        type="button"
        className="seroma-lang-trigger"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label="Idioma da interface"
        onClick={() => setOpen((v) => !v)}
      >
        <span>{current.nativeName}</span>
        <ChevronDown size={12} />
      </button>

      {open ? (
        <div className="seroma-lang-menu" role="listbox" aria-label="Selecionar idioma">
          {LANGUAGES.map((lang) => (
            <button
              key={lang.code}
              type="button"
              role="option"
              aria-selected={lang.code === value}
              className="seroma-lang-option"
              data-active={lang.code === value}
              onClick={() => {
                onChange(lang.code);
                setOpen(false);
              }}
            >
              {lang.nativeName}
            </button>
          ))}
        </div>
      ) : null}
    </div>
  );
}
