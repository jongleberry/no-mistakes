import { ActionButton } from "./action-button";
import { LinkButton } from "./link-button";

export function Page() {
  return (
    <div>
      <ActionButton>Save</ActionButton>
      <LinkButton>Items</LinkButton>
    </div>
  );
}
