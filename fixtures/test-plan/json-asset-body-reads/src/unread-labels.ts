import catalog from '../labels/unread.json';

export function unreadLabel(id: string) {
  return catalog.find((entry) => entry.id === id)?.value;
}
