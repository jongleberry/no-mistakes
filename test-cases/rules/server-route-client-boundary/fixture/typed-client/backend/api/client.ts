import axios, { type AxiosInstance } from "axios";

const orders = axios.create() as AxiosInstance;
orders.get("/orders");

const reports = axios.create() satisfies AxiosInstance;
reports.get("/reports");

const cache = new Map<string, string>() as ReadonlyMap<string, string>;
cache.get("/orders");
