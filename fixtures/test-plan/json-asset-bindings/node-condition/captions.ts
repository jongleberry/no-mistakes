import phrases from './catalog/phrases.json' with { type: 'json' };

export function caption(id: keyof typeof phrases) {
  return phrases[id];
}
