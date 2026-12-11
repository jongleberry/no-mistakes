import catalog from '../labels/details.json';

export function color(name: keyof typeof catalog.colors) {
  return catalog.colors[name];
}
