import dynamic from "next/dynamic";

const Body = dynamic(() => import(`../../ui/Loader`).then((ui) => ui.Loader), { ssr: false });

export default function Page() {
  return <Body />;
}
