type Props = Record<string, unknown>;

export default ((props: Props) => <button {...props} />) satisfies (props: Props) => unknown;
