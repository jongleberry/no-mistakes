import * as UI from "../ui";
import {
  ActionButton,
  DynamicLink,
  Either,
  Fallback,
  Forwarded,
  ItemsLink,
  Primary,
  PropsButton,
  Spread,
} from "../ui";
import { ActionButton as Direct } from "../ui/action-button";
import Renamed from "../ui/primary";

export function Bad({ label, on }: { label: string; on: boolean }) {
  return (
    <div>
      <Direct>
        <a href="/items">direct import</a>
      </Direct>
      <ActionButton>
        <a href="/items">through a barrel</a>
      </ActionButton>
      <PropsButton>
        <a href="/items">props.children</a>
      </PropsButton>
      <ItemsLink>
        <button type="button">button in a link</button>
      </ItemsLink>
      <Primary>
        <a href="/items">re-exported default</a>
      </Primary>
      <Renamed>
        <a href="/items">default import</a>
      </Renamed>
      <UI.ActionButton>
        <a href="/items">namespace import</a>
      </UI.ActionButton>
      <Forwarded>
        <a href="/items">forwarded children</a>
      </Forwarded>
      <Spread tone="quiet">
        <a href="/items">spread children</a>
      </Spread>
      <Fallback busy={on}>
        <a href="/items">fallback children</a>
      </Fallback>
      <ActionButton children={<a href="/items">children attribute</a>} />
      <ActionButton>{on ? <a href="/items">branch</a> : null}</ActionButton>
      <button type="button">{on && <a href="/items">and</a>}</button>
      <ActionButton>{label}</ActionButton>
      <Either on={on}>
        <a href="/items">one render path</a>
      </Either>
      <DynamicLink href={label}>
        <button type="button">unknown href</button>
      </DynamicLink>
      <ActionButton>
        <Unknown />
      </ActionButton>
      <Either on={on}>
        <a href={label}>unknown href in either</a>
      </Either>
      <Either on={on}>
        <Unknown />
      </Either>
      <Either on={on}>{label}</Either>
      <DynamicLink href={label}>
        <a href={label}>unknown href in dynamic link</a>
      </DynamicLink>
      <DynamicLink href={label}>
        <Unknown />
      </DynamicLink>
      <DynamicLink href={label}>{label}</DynamicLink>
    </div>
  );
}

import { Unknown } from "some-package";
