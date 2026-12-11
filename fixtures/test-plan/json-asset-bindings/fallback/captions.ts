export async function caption(id: string) {
  const filename = 'phrases';
  const { default: phrases } = await import(`./${filename}.json`);
  return phrases[id];
}
