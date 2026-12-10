CREATE TYPE widget_state AS ENUM ('active');
CREATE TABLE widgets (id integer, state widget_state);
CREATE MATERIALIZED VIEW widget_states AS SELECT state AS current_state FROM widgets;
CREATE VIEW displayed_states AS SELECT current_state FROM widget_states;
DROP TYPE widget_state CASCADE;
