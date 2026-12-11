CREATE TYPE widget_state AS ENUM ('active');
CREATE TABLE widgets (id integer, state widget_state);
CREATE MATERIALIZED VIEW widget_states AS
    WITH source AS (SELECT state FROM widgets)
    SELECT state AS current_state FROM source;
CREATE VIEW displayed_states AS SELECT current_state FROM widget_states;
