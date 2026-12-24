export async function load() {
  const { tax } = await import('../barrel');
  return tax(1);
}
