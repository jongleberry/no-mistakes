export async function quote() {
  const { cost } = await import('../barrel/named');
  return cost(1);
}
