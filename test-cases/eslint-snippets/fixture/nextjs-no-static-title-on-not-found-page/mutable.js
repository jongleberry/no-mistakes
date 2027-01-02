import { notFound as missing } from "next/navigation";
let head = { title: "Lab ledger" };
function Screen() {
  if (!visible) missing();
  return null;
}
export { head as metadata, Screen as default };
