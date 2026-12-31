const services = (require as any)("../client");
services.api.get("/wrapped");
services.store.get("quiet");
