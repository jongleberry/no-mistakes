type Props = Record<string, unknown>;
declare const chooseFirst: boolean;

function Drops(_props: Props) {
  return <button />;
}

const Left = (props: Props) => <Drops {...props} />;
const Right = (props: Props) => <Drops {...props} />;

export const Join = (props: Props) => chooseFirst ? <Left {...props} /> : <Right {...props} />;
