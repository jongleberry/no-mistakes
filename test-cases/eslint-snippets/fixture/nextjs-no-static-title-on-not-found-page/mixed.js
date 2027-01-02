import { notFound as missing } from "next/navigation";
export const metadata = { title: "Lab ledger" };
export default function Screen() {
  if (!visible) router().notFound();
  return null;
}
