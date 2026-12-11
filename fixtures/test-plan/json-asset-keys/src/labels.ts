import catalog from '../labels/en.json';

export function label(id: string) {
  return catalog.find((entry) => entry.id === id)?.value;
}
