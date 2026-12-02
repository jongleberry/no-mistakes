import * as UI from "./components";
import { Button as Action, DropsProps, Filters } from "./components";
import DefaultButton, { Button as RelayedButton } from "./component-relay";

const legacy = { "data-testid": "save" };
const canonical = { "data-pw": "save" };
const composed = { ...legacy, role: "button" };
const renamed = { "data-qa": "save" };

export const Screen = () => <>
  <Action {...legacy} />
  <UI.Panel {...legacy} />
  <DefaultButton {...composed} />
  <RelayedButton {...legacy} />
  <Action {...canonical} />
  <Action {...renamed} />
  <Action {...legacy} data-testid="explicit" />
  <DropsProps {...legacy} />
  <Filters {...legacy} />
</>;

export const Suppressed = () => (
  // no-mistakes-disable-next-line playwright-consistent-component-attribute
  <Action {...legacy} />
);
