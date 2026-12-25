import { Widget } from "../../src/bound/Widget";
import { loadUser } from "../../src/bound/user";

export default function Page() {
  loadUser();
  return <Widget />;
}
