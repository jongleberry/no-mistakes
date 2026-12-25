export async function loadPrices() {
  const { prices } = await import('../require/import-equals-reexported.cjs');
  return prices.price(1);
}
