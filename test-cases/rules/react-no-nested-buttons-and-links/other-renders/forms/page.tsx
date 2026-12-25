import { Deep, Renamed, UI } from "./outer";
import { Card, Pong } from "./parts";
import * as All from "./outer";
import { Arrow, Copied, Destructured, Passed, Renamed as Label, Tested, Titled } from "./props";

export const page = (
  <>
    <Destructured>
      <a href="/x">destructured from props</a>
    </Destructured>
    <Label>
      <a href="/x">renamed children</a>
    </Label>
    <Titled>
      <a href="/x">props.children</a>
    </Titled>
    <Tested>
      <a href="/x">only tested</a>
    </Tested>
    <Arrow>
      <a href="/x">arrow component</a>
    </Arrow>
    <Passed>
      <a href="/x">also passed on</a>
    </Passed>
    <Copied>
      <a href="/x">also copied</a>
    </Copied>
    <Pong>
      <a href="/x">forwarded both ways</a>
    </Pong>
    <UI.Item>
      <a href="/x">export star as</a>
    </UI.Item>
    <Renamed.Item>
      <a href="/x">renamed namespace</a>
    </Renamed.Item>
    <Deep.Item>
      <a href="/x">re-exported namespace import</a>
    </Deep.Item>
    <All.UI.Item>
      <a href="/x">nested member</a>
    </All.UI.Item>
  </>
);

export function spreadCard(props: object) {
  return <Card {...props} />;
}
