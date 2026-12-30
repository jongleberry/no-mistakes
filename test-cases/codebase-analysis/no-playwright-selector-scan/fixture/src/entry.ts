import { computeTotal } from "./service";

export function formatOrder(price: number, quantity: number): string {
  return String(computeTotal(price, quantity));
}
