type Props = Record<string, unknown>;
declare const chooseFirst: boolean;

function Drops(_props: Props) {
  return <button />;
}

const Left = (props: Props) => <Drops {...props} />;
const Right = (props: Props) => <Drops {...props} />;

export const Join = (props: Props) => chooseFirst ? <Left {...props} /> : <Right {...props} />;

const CycleTail = (props: Props) => <CycleJoin {...props} />;
const CycleLeft = (props: Props) => <CycleTail {...props} />;
const CycleRight = (props: Props) => <CycleTail {...props} />;

export const CycleJoin = (props: Props) => chooseFirst ? <CycleLeft {...props} /> : <CycleRight {...props} />;
