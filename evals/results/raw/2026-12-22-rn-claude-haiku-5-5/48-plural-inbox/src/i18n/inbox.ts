import { getLocales } from 'expo-localization';

// Plural forms for the inbox line. `zero` is used when count is 0, `one` when
// count is 1, and `other` for everything else. `{count}` is replaced at runtime.
type PluralForms = {
  zero: string;
  one: string;
  other: string;
};

type InboxStrings = {
  newMessagesLine: PluralForms;
  newMessageButton: string;
  clearButton: string;
};

const en: InboxStrings = {
  newMessagesLine: {
    zero: 'No new messages',
    one: 'You have {count} new message',
    other: 'You have {count} new messages',
  },
  newMessageButton: 'New message',
  clearButton: 'Clear',
};

const fr: InboxStrings = {
  newMessagesLine: {
    zero: 'Aucun nouveau message',
    one: 'Vous avez {count} nouveau message',
    other: 'Vous avez {count} nouveaux messages',
  },
  newMessageButton: 'Nouveau message',
  clearButton: 'Effacer',
};

function currentLanguageCode(): string {
  const locale = getLocales()[0];
  return locale?.languageCode?.toLowerCase() ?? 'en';
}

export function getInboxStrings(): InboxStrings {
  return currentLanguageCode() === 'fr' ? fr : en;
}

export function formatNewMessagesLine(count: number, forms: PluralForms): string {
  const template = count === 0 ? forms.zero : count === 1 ? forms.one : forms.other;
  return template.replace('{count}', String(count));
}
