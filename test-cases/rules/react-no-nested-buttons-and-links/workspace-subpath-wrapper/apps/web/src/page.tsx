import { SaveButton, CleanSaveButton } from "./save-button";
import { BarrelButton } from "./barrel";

export function Page() {
  return (
    <div>
      <SaveButton><a href="/items">Items</a></SaveButton>
      <BarrelButton><a href="/barrel">Barrel</a></BarrelButton>
      <CleanSaveButton>Save</CleanSaveButton>
    </div>
  );
}
