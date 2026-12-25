import dynamic from "next/dynamic";

const Body = dynamic(() => import("../../ui/Loader").then((ui) => ui.Loader), { ssr: false });
const Other = dynamic(() => import("../../ui/Loader").then((ui) => ({ default: ui.Loader })));

export default function Page() {
  return (
    <>
      <Body />
      <Other />
    </>
  );
}
