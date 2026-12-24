import catalog from '../labels/read.json';

export function readLabel(id: string) {
  return catalog.find((entry) => entry.id === id)?.value;
}
