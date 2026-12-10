import.meta.glob("./assets/migrations/*.sql");
import.meta.glob("./assets/migrations/*.sql", { eager: true });
import.meta.glob("./assets/migrations/*.sql", { base: "./src" });
import.meta.glob("./migrations/*.sql", { base: "./assets" });
import.meta.glob("./assets/migrations/*.sql", { base: "/src" });
import.meta.glob("./assets/migrations/*.sql", getOptions());
import.meta.glob("/assets/migrations/*.sql");
import.meta.glob("./assets/migrations/*.sql", ...getOptions());
import.meta.glob(...["./assets/migrations/*.sql", { base: "./src" }]);
