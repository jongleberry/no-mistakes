import {
  DefaultControlButton,
  DefaultExprButton,
  DefaultTextButton,
  DestructuredDefaultButton,
  MemberWrapperButton,
  ParagraphButton,
  SuppressedDefaultControlButton,
  TextWrapperButton,
  WrappedSpreadButton,
} from "./components";

export function Page() {
  return (
    <div>
      <ParagraphButton><a href="/p">p</a></ParagraphButton>
      <ParagraphButton>Save</ParagraphButton>
      <TextWrapperButton><a href="/t">t</a></TextWrapperButton>
      <TextWrapperButton>Save</TextWrapperButton>
      <MemberWrapperButton><a href="/m">m</a></MemberWrapperButton>
      <MemberWrapperButton>Save</MemberWrapperButton>
      <DefaultTextButton><a href="/items">Items</a></DefaultTextButton>
      <DefaultTextButton>Ok</DefaultTextButton>
      <DestructuredDefaultButton><a href="/more">More</a></DestructuredDefaultButton>
      <DestructuredDefaultButton />
      <DefaultControlButton>Ok</DefaultControlButton>
      <SuppressedDefaultControlButton />
      <DefaultExprButton>Ok</DefaultExprButton>
      <WrappedSpreadButton><a href="/s">s</a></WrappedSpreadButton>
      <WrappedSpreadButton>Save</WrappedSpreadButton>
    </div>
  );
}
