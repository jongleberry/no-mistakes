import React, { lazy as deferred } from "react";
import * as UI from "react";
import { forwarded as alias, direct, renamed, unknown, loop, mutable } from "../lib/index.js";
import fallback from "../lib/index.js";
import { starred } from "../lib/barrel";
import { absent } from "../lib/absent";

const Card = React.lazy(() => import("../lib/Card.js"));
const Footer = deferred(() => import("../lib/Footer"));
const AlsoCard = UI.lazy(() => import("../lib/Card"));
const Unused = deferred(() => import("../lib/Unused"));
const Shadowed = deferred(() => import("../lib/Unused"));
const Computed = deferred(() => import(window.location.pathname));
const lazy = (_: unknown) => Card;
const Fake = lazy(() => import("../lib/Unused"));

export default function Page({ Shadowed }: any) {
  const path = "/api" + "/local";
  void fetch(path);
  void fetch(alias);
  void fetch(direct);
  void fetch(renamed);
  void fetch(fallback);
  void fetch(unknown);
  void fetch(starred);
  void fetch(absent);
  void fetch("/api" + "/binary");
  void fetch("1" - "2");
  void fetch(loop);
  void fetch(mutable);
  function nested(path: string, alias: string) {
    void fetch(path);
    void fetch(alias);
  }
  return <><Card /><Footer /><AlsoCard /><Shadowed /><Computed /><Fake /></>;
}
