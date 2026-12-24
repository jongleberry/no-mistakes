export function shipping(weight: number, perKilo: number) {
  const base = weight * perKilo;
  const handling = 4;
  const surcharge = base * 0.05;
  const total = base + handling + surcharge;
  const rounded = Math.round(total * 100) / 100;
  console.log("shipping", weight, perKilo, rounded);
  return { weight, perKilo, total: rounded };
}
