CREATE TABLE retained (id integer);
ALTER INDEX external.sites_id ATTACH PARTITION external.site_id;
