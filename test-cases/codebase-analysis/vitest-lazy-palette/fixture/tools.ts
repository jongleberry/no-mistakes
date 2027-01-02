export async function swatch() {
  const { blush: shade } = await import('./paints')
  return shade
}
