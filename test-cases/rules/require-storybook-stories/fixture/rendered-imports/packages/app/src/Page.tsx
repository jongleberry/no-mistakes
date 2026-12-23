import { Dialog } from "@vendor/dialog";
import { Panel } from "@acme/ui";
import { Aliased } from "@/Aliased";
import DefaultAliased from "@/DefaultAliased";
import * as Kit from "@/kit";
import { Avatar, Renamed, Starred } from "@/widgets";
import { Legacy } from "@/legacy.js";
import Logo from "@/logo.svg";
import { Emitted } from "./Emitted.js";
import { Relative } from "./Relative";
import { Tag } from "./widgets";
import type { OnlyTyped } from "@/OnlyTyped";

export function Page({ typed }: { typed?: typeof OnlyTyped }) {
  return (
    <Dialog data-typed={typed}>
      <Relative />
      <Emitted />
      <Aliased />
      <DefaultAliased />
      <Kit.Member />
      <Avatar />
      <Renamed />
      <Starred />
      <Tag />
      <Panel />
      <Legacy />
      <Logo />
    </Dialog>
  );
}
