import { forwardRef, memo } from "react";
import { Imported } from "./imported";
import { observer } from "mobx-react-lite";
import { withOptions, withTheme } from "./theme";

function OrderCard() {
  return <article>Order</article>; // report
}
export const MemoOrderCard = memo(OrderCard);

const UserCard = () => <article>User</article>; // report
export const MemoUserCard = memo(UserCard, (previous, next) => previous === next);

function InputCard(props: object, ref: React.Ref<HTMLInputElement>) {
  return <input ref={ref} />; // report
}
export const MemoInputCard = memo(forwardRef(InputCard));

function TaggedCard() {
  return <article data-pw="tagged-card">Tagged</article>;
}
export const MemoTaggedCard = memo(TaggedCard);
export const MemoTaggedCompared = memo(TaggedCard, (previous, next) => previous === next);

function PrivateCard() {
  return <article>Private</article>;
}
const MemoPrivateCard = memo(PrivateCard);

function ObservedCard() {
  return <article>Observed</article>; // report
}
export const Observed = observer(ObservedCard);

function ThemedCard() {
  return <article>Themed</article>;
}
export const Themed = withTheme(ThemedCard);

export const MemoImported = memo(Imported);

export function Page() {
  return (
    <main data-pw="page">
      <MemoPrivateCard />
    </main>
  );
}

const settings = { theme: "dark" };
export const Configured = withOptions(settings, () => <article>Configured</article>); // report
export const ConfiguredTagged = withOptions(settings, () => <article data-pw="configured" />);
