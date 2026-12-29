export function ticketPrice(age) {
  if (age < 6) return 0;
  if (age < 16) return 3;
  return 8;
}
