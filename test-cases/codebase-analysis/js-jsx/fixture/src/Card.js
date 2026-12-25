import { price } from "./compare.js";

export function Card({ item }) {
  return <article title="card.title">{price(item.cents)}</article>;
}
