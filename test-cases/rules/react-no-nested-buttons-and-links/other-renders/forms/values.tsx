import * as Parts from "./parts";
import { Card } from "./parts";
import { UI } from "./outer";

function Local({ children }: { children: unknown }) {
  return <button type="button">{children}</button>;
}

Local.displayName = "Local";
Card.displayName = "Card";

register(Parts.Menu, UI.Item, Local);

export const lazy = () => require("./barrel");
