import phrases from './phrases.json';

export function caption(id: keyof typeof phrases) {
  return phrases[id];
}
