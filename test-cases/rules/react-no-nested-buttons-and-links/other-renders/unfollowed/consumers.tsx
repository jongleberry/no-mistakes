import dynamic from "next/dynamic";
import { Outer, Valued } from "./valued";

const Loaded = dynamic(() => import("./lazy"));

export const Consumers = ({ Slot }: { Slot: any }) => (
  <>
    <Slot as={Valued} />
    <Slot as={Outer} />
    <Loaded>
      <a href="/x">loaded lazily</a>
    </Loaded>
  </>
);
