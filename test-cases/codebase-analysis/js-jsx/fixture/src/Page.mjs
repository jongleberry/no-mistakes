import { Card } from "./Card.js";

export function Page({ items }) {
  return (
    <>
      {items.map((item) => (
        <Card key={item.id} item={item} />
      ))}
    </>
  );
}
