import * as UI from "@acme/ui";
import { Page } from "./Page";

export default { component: Page };
export const InStack = {
  render: () => (
    <UI.Stack>
      <Page />
    </UI.Stack>
  ),
};
