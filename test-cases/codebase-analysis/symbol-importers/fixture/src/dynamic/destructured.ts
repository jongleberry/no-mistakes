export async function load() {
  const { price } = await import('../price');
  return price(1);
}
