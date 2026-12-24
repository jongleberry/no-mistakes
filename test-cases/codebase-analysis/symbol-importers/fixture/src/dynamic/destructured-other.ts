export async function loadTax() {
  const { tax } = await import('../price');
  return tax(1);
}
