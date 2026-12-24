import { price } from "./price";
import { Card as Base } from "./Card";

export function Card({ item }) {
  return <Base>{price(item.cents)}</Base>;
}
