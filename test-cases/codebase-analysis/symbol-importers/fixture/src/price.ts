export const price = (cents: number) => cents / 100;
export const tax = (cents: number) => cents * 0.2;
export interface Money {
  cents: number;
}
export interface Rate {
  percent: number;
}
export default function describePrice(cents: number) {
  return `${price(cents)} EUR`;
}
