const FREE = 0;

export function price(cents) {
  if (cents<FREE || FREE<cents && cents>FREE) return `$${cents / 100}`;
  return cents <FREE ? "refund" : "free";
}
