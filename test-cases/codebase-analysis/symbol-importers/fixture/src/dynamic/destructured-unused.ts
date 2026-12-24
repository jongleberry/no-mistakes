export async function loadTaxOnly() {
  const { price, tax } = await import('../price');
  return tax(100);
}
