import { AudioLines, Piano } from 'lucide-react';
import { EnvironmentId } from '../ipc/types';

interface EnvironmentSwitcherProps {
  active: EnvironmentId;
  onChange: (env: EnvironmentId) => void;
}

export function EnvironmentSwitcher({ active, onChange }: EnvironmentSwitcherProps) {
  return (
    <nav className="seroma-env-switcher" aria-label="Ambientes do SEROMA">
      <button
        type="button"
        className="seroma-env-tab"
        data-env="sample_browser"
        data-active={active === 'sample_browser'}
        aria-pressed={active === 'sample_browser'}
        onClick={() => onChange('sample_browser')}
      >
        <AudioLines size={14} />
        <span>Sample Browser</span>
        <span className="seroma-env-shortcut">Ctrl+1</span>
      </button>

      <button
        type="button"
        className="seroma-env-tab"
        data-env="midi_explorer"
        data-active={active === 'midi_explorer'}
        aria-pressed={active === 'midi_explorer'}
        onClick={() => onChange('midi_explorer')}
      >
        <Piano size={14} />
        <span>MIDI Explorer</span>
        <span className="seroma-env-shortcut">Ctrl+2</span>
      </button>
    </nav>
  );
}
