export async function taxLater() {
  const { tax } = await import('../price');
  return tax(1);
}
