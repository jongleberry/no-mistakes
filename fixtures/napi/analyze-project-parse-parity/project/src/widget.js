import { Setting } from "./setting";

export const setting = new Setting({ key: "nav.setting" });

export function Widget() {
  return <a href="nav.href">{"nav.child"}</a>;
}
