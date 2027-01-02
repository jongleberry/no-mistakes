import { notFound as missing } from "next/navigation";
// no-mistakes-disable-next-line nextjs-no-static-title-on-not-found-page -- public catalog
export const metadata = { title: "Lab ledger" };
export default function Screen() {
  if (!visible) missing();
  return null;
}
