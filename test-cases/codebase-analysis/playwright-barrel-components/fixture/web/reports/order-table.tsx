import { serverApi } from "./client";
export function OrderTable() {
  serverApi.get("/v1/orders");
  return <table />;
}
