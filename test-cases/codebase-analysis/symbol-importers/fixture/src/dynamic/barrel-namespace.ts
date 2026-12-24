export async function load() {
  const { pricing } = await import('../barrel/namespace');
  return pricing.price(1);
}
