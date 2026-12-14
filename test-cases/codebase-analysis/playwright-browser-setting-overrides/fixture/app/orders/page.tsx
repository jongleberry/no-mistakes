import { FallbackBtn } from "../components/FallbackBtn";
import { RestoredBtn } from "../components/RestoredBtn";
import { RootBtn } from "../components/RootBtn";
import { StaleBtn } from "../components/StaleBtn";

export default function OrdersPage() {
  return (
    <div>
      <RootBtn />
      <StaleBtn />
      <RestoredBtn />
      <FallbackBtn />
    </div>
  );
}
