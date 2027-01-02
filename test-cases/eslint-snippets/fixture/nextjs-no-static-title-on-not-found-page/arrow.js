import { notFound as missing } from "next/navigation";
export const metadata = { title: "Lab ledger" };
const Screen = () => {
  if (!visible) missing();
  return null;
};
export default Screen;
