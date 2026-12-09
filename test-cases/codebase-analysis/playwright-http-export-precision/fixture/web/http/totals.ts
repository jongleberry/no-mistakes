import { serverApi } from "./client";

export const getTotals = async () => serverApi.get("/v1/totals");

export const getUnrelated = () => 1;
