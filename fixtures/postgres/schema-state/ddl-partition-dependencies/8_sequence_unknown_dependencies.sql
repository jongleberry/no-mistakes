CREATE SEQUENCE configured_sequence;
CREATE TABLE ticket_allocator (id bigint DEFAULT nextval('configured_sequence'));
CREATE TABLE prior_ticket (id oid);
CREATE INDEX previous_ticket ON prior_ticket ((id <> 'configured_sequence'::regclass));
CREATE TABLE retained (id integer PRIMARY KEY);
DROP SEQUENCE configured_sequence CASCADE;
