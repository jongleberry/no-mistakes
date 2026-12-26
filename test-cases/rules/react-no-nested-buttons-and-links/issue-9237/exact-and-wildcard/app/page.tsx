import { Button } from "../packages/ui/src/button";
import { IconButton } from "../packages/ui/src/icons/icon-button";
import { DsButton } from "../packages/ds/src/button";
import { DsIconButton } from "../packages/ds/src/icons/icon-button";

export function Page() {
  return (
    <div>
      <Button>Save</Button>
      <IconButton>Close</IconButton>
      <DsButton>Open</DsButton>
      <DsIconButton>Edit</DsIconButton>
    </div>
  );
}
