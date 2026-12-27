import { JOINED_PRODUCT_PATH, PRODUCT_CONSTANT_PATH, STATIC_TEMPLATE_PRODUCT_PATH } from "@web/lib/paths";

export default async function ProductPage({ params }: { params: { sku: string } }) {
  await fetch(PRODUCT_CONSTANT_PATH);
  await fetch(STATIC_TEMPLATE_PRODUCT_PATH);
  await fetch(JOINED_PRODUCT_PATH);
  await fetch(`/api/pastebin/products/${params.sku}`);
  return <main>product</main>;
}
