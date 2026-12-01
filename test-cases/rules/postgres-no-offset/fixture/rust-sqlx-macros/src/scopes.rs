use ::sqlx::query as run;

trait Queries {
    fn required(&self);

    fn default(&self) {
        run("SELECT id FROM accounts OFFSET 4");
    }
}

fn closures() {
    (|| run("SELECT id FROM accounts OFFSET 5"))();
    (|run: fn(&str)| run("SELECT id FROM accounts OFFSET 6"))(our_query);
}
