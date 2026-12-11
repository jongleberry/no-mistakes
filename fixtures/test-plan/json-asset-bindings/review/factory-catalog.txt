import phrases from './phrases.json';

export function caption(id: string) {
  const scoped = (key: string) => phrases[`${id}.${key}` as keyof typeof phrases];
  return { text: phrases[id as keyof typeof phrases], scoped };
}
