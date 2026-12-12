import translations from './catalog/translations/en.json';
import copies from './catalog/copies.json';
import aliases from './catalog/aliases.json';

export function t(key: string) {
  const alias = aliases.find(row => row.alias === key);
  const copy = copies.find(row => row.id === alias?.copyId);
  return translations.messages.find(row => row.id === copy?.id || `messages.${row.id}` === copy?.id)?.value;
}
