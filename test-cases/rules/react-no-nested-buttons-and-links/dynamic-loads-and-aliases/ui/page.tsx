import { CleanButton } from "./untouched/clean-button";
import { ExportStarButtons, ReexportButtons } from "@/ui";
import { LowercaseButton } from "./aliased/lowercase-button";
import { ReassignedButton } from "./aliased/reassigned-button";
import * as AliasedUI from "./aliased/ns-member-button";

function Mdx(_props: { components: unknown }) {
  return null;
}

function Slot(_props: { as: unknown }) {
  return null;
}

function Plain({ children }: { children?: React.ReactNode }) {
  return <div>{children}</div>;
}

function require<T>(value: T | null): T {
  if (value === null) {
    throw new Error("missing");
  }
  return value;
}

export async function loadAssets(locale: string, theme: string, name: string) {
  await import(`../messages/${locale}.json`);
  await import(`../styles/${theme}.css`);
  await import(`../icons/${name}.svg?url`);
}

export function useShadowedRequire(user: string | null) {
  const { CleanButton: _ignored } = require("@unresolved/shadowed");
  void require("@unresolved/shadowed-member").CleanButton;
  return require(user);
}

const button = LowercaseButton;
let Tag = ReassignedButton;
const X = AliasedUI;

export function Page({ flag }: { flag: boolean }) {
  if (flag) {
    Tag = Plain;
  }
  return (
    <div>
      <CleanButton>Save</CleanButton>
      <Mdx components={ExportStarButtons} />
      <Mdx components={ReexportButtons} />
      <Slot as={button} />
      <Tag>
        <a href="/r">r</a>
      </Tag>
      <Slot as={X.NsMemberButton} />
    </div>
  );
}
