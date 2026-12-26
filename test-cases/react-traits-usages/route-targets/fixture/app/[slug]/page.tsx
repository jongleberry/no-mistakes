import { Widget } from "../Widget";

export function Route() {
  void fetch("/api/route");
  return <Widget />;
}
