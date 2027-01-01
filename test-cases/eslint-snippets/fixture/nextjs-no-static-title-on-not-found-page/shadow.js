import { notFound as missing } from "next/navigation";
export const metadata = { title: "Lab ledger" };
export default function Screen(missing) {
  if (!visible) missing();
  return null;
}
