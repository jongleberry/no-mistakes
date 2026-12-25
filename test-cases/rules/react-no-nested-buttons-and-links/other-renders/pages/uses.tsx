import { Aliased, Memoized, Referenced, Typed } from "../ui/named";
import { ArrowBody, AsChild, Guarded, OrOutside, Passed, TernaryReturn } from "../ui/renders";

export function Uses({ on }: { on: boolean }) {
  return (
    <div>
      <AsChild asChild>
        <a href="/x">clone element</a>
      </AsChild>
      <TernaryReturn wrap={on}>
        <a href="/x">ternary return</a>
      </TernaryReturn>
      <ArrowBody wrap={on}>
        <a href="/x">arrow body</a>
      </ArrowBody>
      <OrOutside on={on}>
        <a href="/x">or outside</a>
      </OrOutside>
      <Passed on={on}>
        <a href="/x">passed to a function</a>
      </Passed>
      <Guarded>
        <a href="/x">guarded</a>
      </Guarded>
      <Referenced>
        <a href="/x">forwardRef</a>
      </Referenced>
      <Memoized>
        <a href="/x">memo</a>
      </Memoized>
      <Typed>
        <a href="/x">interface beside</a>
      </Typed>
      <Aliased>
        <a href="/x">type beside</a>
      </Aliased>
    </div>
  );
}
