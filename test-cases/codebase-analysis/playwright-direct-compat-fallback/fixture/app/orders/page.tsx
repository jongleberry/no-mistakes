import { DirectBtn } from "../components/DirectBtn";
import { FallbackBtn } from "../components/FallbackBtn";
import { NestedBtn } from "../components/NestedBtn";
import { RootBtn } from "../components/RootBtn";

export default function OrdersPage() {
  return (
    <div>
      <RootBtn />
      <NestedBtn />
      <DirectBtn />
      <FallbackBtn />
    </div>
  );
}
