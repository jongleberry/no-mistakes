import { Button } from "./components";
import { Missing } from "./missing-components";
declare function loadProps(): Record<string, unknown>;
const dynamic = loadProps();
const legacy = { "data-testid": "save" };
export const Unknown = () => <>
  <Button {...dynamic} />
  <Missing {...legacy} />
</>;
