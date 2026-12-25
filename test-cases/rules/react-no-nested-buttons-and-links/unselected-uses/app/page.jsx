import { OutsideButton } from "../ui/outside-button";
import { OutsideCleanButton } from "../ui/outside-clean-button";

export function AppPage() {
  return (
    <div>
      <OutsideButton>
        <a href="/items">Items</a>
      </OutsideButton>
      <OutsideCleanButton>Save</OutsideCleanButton>
    </div>
  );
}
