import phrases from '../phrases.json';
export function caption(key: keyof typeof phrases) { return phrases[key]; }
