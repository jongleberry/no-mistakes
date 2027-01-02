import nav = require("next/navigation");
export const metadata = { title: "Lab ledger" };
export default function Screen() {
  if (!visible) nav.notFound();
  return null;
}
