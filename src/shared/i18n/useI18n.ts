import { useSessionStore } from '../state/useSessionStore';
import { getMessages, LanguageCode, Messages } from './translations';

export function useI18n(): {
  language: LanguageCode;
  t: Messages;
  setLanguage: (lang: LanguageCode) => void;
} {
  const language = useSessionStore((s) => s.session.language);
  const setLanguage = useSessionStore((s) => s.setLanguage);
  return {
    language,
    t: getMessages(language),
    setLanguage,
  };
}
