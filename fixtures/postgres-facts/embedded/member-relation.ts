import { sql as tag } from "@example/db";
tag.unsafe = () => "SELECT * FROM archive";
tag.unsafe`SELECT * FROM users`;
tag.stable`SELECT * FROM accounts`;
