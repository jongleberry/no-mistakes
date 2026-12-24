import { Dialog } from "@vendor/dialog";
import { Panel } from "@acme/ui";
import { Aliased } from "@/Aliased";
import Banner from "@/banner";
import Card, { CardTitle } from "@/card";
import DefaultAliased from "@/DefaultAliased";
import * as Kit from "@/kit";
import { Avatar, Imported, Renamed, Starred, StatusBadge } from "@/widgets";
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
      <Banner />
      <Card />
      <CardTitle />
      <DefaultAliased />
      <Kit.Member />
      <Avatar />
      <Imported />
      <Renamed />
      <Starred />
      <StatusBadge />
      <Tag />
      <Panel />
      <Legacy />
      <Logo />
    </Dialog>
  );
}
