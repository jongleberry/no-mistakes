import { ForwardingButton, NonForwardingButton } from "@demo/ui";

const legacy = { "data-testid": "save" };

export const Screen = () => (
  <>
    <ForwardingButton {...legacy} />
    <NonForwardingButton {...legacy} />
  </>
);
