import { notFound as missing } from "next/navigation";
export const metadata = { title: "Lab ledger", ...extra };
export default function Screen() {
  if (!visible) missing();
  return null;
}
