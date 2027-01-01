import missing from "next/navigation";
export const revalidate = 30;
export const metadata = { title: "Lab ledger" };
export default function Screen() {
  if (!visible) missing();
  else missing.notFound();
  return null;
}
