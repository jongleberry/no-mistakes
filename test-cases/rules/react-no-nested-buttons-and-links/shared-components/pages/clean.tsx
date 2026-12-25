import {
  ActionButton,
  DynamicLink,
  Either,
  Fallback,
  Forwarded,
  ItemsLink,
  Panel,
  Primary,
  PropsButton,
  Spread,
} from "../ui";
import { Unknown } from "some-package";

export function Clean({ label, on }: { label: string; on: boolean }) {
  return (
    <div>
      <ActionButton>Save</ActionButton>
      <PropsButton>
        <span>{"Save"}</span>
      </PropsButton>
      <ItemsLink>
        <em>Items</em>
      </ItemsLink>
      <Primary>{on ? "Hide" : "Show"}</Primary>
      <Forwarded>{on && "Save"}</Forwarded>
      <Spread tone="quiet">Save</Spread>
      <Fallback busy={on} />
      <Panel>
        <a href="/items">Items</a>
      </Panel>
      <Unknown>
        <a href="/items">Items</a>
      </Unknown>
      <Either on={on}>Save</Either>
      <DynamicLink href={label}>
        <span>Items</span>
      </DynamicLink>
      <button type="button">{on ? "Hide" : "Show"}</button>
      <button type="button">{on ? undefined : null}</button>
    </div>
  );
}
