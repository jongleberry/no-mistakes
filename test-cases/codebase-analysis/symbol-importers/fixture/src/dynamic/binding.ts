export async function loadBinding() {
  const prices = await import('../price');
  return prices.price(1);
}
