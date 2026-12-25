export async function loadPrices() {
  const { prices } = await import('../static/namespace-reexported');
  return prices.price(1);
}
