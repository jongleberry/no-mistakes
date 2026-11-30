export function deliveryFee(express: boolean) {
  if (express) return 12;
  return 4;
}

// no-mistakes-disable-next-line crap
export function pickupFee(priority: boolean) {
  return priority ? 2 : 0;
}
