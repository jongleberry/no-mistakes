import * as nav from "next/navigation";
import { build } from "./head";
export const metadata = build({ title: "Lab ledger" });
export default function Screen() {
  if (!visible) nav.notFound();
  return null;
}
