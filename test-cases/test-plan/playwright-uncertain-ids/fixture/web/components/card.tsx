import { cardId } from "./ids";

export function Card({ name }: { name?: string }) {
  const id = cardId(name);
  return <div data-testid={id} />;
}
