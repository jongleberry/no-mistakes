import { Action, AppLink } from "./shared";
import { Menu } from "some-package";

export const Page = ({ url, label }: { url: string; label: string }) => (
  <>
    <Action>
      <a href={url}>Docs</a>
    </Action>
    <AppLink href="/x">
      <Menu />
    </AppLink>
    <Action>{label}</Action>
    <AppLink href="/x">{label}</AppLink>
    <Action>Save</Action>
    <AppLink href="/x">
      <span>Docs</span>
    </AppLink>
  </>
);
