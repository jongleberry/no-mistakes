import { currentId } from "./ids";

export function Current() {
  return <div data-testid={currentId} />;
}
