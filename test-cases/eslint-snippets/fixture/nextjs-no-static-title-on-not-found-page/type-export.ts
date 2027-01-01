type Info = string;
export { type Info };
import { notFound as missing } from "next/navigation";
export const metadata = { title: "Lab ledger" };
const Screen = (() => {
  if (!visible) missing();
  return null;
}) satisfies Component;
export default Screen;
