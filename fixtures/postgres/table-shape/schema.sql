CREATE TYPE report_types AS ENUM ('daily');
CREATE TYPE job_types AS ENUM ('reindex');
CREATE TYPE order_change_types AS ENUM ('status');

CREATE TABLE order_revisions (
  id uuid,
  order_id uuid NOT NULL,
  revised_by_id uuid,
  changes jsonb NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE orders (
  id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE article_votes (
  user_id uuid,
  score smallint NOT NULL,
  PRIMARY KEY (user_id)
);

CREATE TABLE thread_votes (
  user_id uuid,
  score smallint NOT NULL,
  PRIMARY KEY (user_id)
);

CREATE TABLE comment_votes (
  user_id uuid,
  score smallint NOT NULL,
  PRIMARY KEY (user_id)
);

CREATE TABLE content_votes (
  user_id uuid,
  score smallint NOT NULL,
  target_table text NOT NULL,
  target_id uuid,
  PRIMARY KEY (user_id, target_id)
);

CREATE TABLE order_status_changes (
  id uuid,
  change_type order_change_types NOT NULL,
  changed_by_id uuid NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE invoice_status_changes (
  id uuid,
  change_type order_change_types NOT NULL,
  changed_by_id uuid NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE payment_status_changes (
  id uuid,
  change_type order_change_types NOT NULL,
  changed_by_id uuid NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE refund_status_changes (
  id uuid,
  change_type order_change_types NOT NULL,
  changed_by_id uuid NOT NULL,
  changed_at timestamp with time zone,
  PRIMARY KEY (id)
);

CREATE TABLE draft_changes (
  id uuid,
  change_type order_change_types NOT NULL,
  changed_by_id uuid NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE split_changes (
  id uuid,
  change_type order_change_types NOT NULL,
  changed_by_id uuid NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE qualified_changes (
  id uuid,
  change_type order_change_types NOT NULL,
  changed_by_id uuid NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE email_work_items (
  lease_token uuid,
  leased_at timestamp with time zone,
  lease_expires_at timestamp with time zone,
  available_at timestamp with time zone NOT NULL,
  attempt_count integer NOT NULL,
  completed_at timestamp with time zone,
  PRIMARY KEY (lease_token)
);

CREATE TABLE domain_events (
  occurred_at timestamp with time zone,
  PRIMARY KEY (occurred_at)
);

CREATE TABLE audit_events (
  occurred_at timestamp with time zone,
  updated_at timestamp with time zone,
  PRIMARY KEY (occurred_at)
);

CREATE TABLE report_export_cursors (
  report_type report_types,
  cursor_report_id uuid NOT NULL,
  updated_at timestamp with time zone NOT NULL,
  PRIMARY KEY (report_type)
);

CREATE TABLE search_reindex_cursors (
  is_singleton boolean,
  cursor_document_id uuid NOT NULL,
  updated_at timestamp with time zone NOT NULL,
  PRIMARY KEY (is_singleton)
);

CREATE TABLE billing_reconciliation_cursors (
  is_singleton boolean,
  reconciled_through_at timestamp with time zone NOT NULL,
  updated_at timestamp with time zone NOT NULL,
  PRIMARY KEY (is_singleton)
);

CREATE TABLE sync_cursors (
  cursor_name text,
  updated_at timestamp with time zone NOT NULL,
  PRIMARY KEY (cursor_name)
);

CREATE TABLE flag_cursors (
  is_singleton boolean,
  cursor_document_id uuid NOT NULL,
  updated_at timestamp with time zone NOT NULL,
  singleton text NOT NULL,
  PRIMARY KEY (is_singleton)
);

CREATE TABLE bare_cursors (
  is_singleton boolean,
  updated_at timestamp with time zone NOT NULL,
  PRIMARY KEY (is_singleton)
);

CREATE TABLE nopk_cursors (
  cursor_id uuid NOT NULL,
  updated_at timestamp with time zone NOT NULL
);

CREATE TABLE tenant_cursors (
  tenant_id uuid,
  job job_types,
  cursor_x uuid NOT NULL,
  updated_at timestamp with time zone NOT NULL,
  PRIMARY KEY (tenant_id, job)
);

CREATE TABLE bad_revisions (
  id uuid,
  order_id uuid NOT NULL,
  revised_by_id uuid,
  changes json,
  updated_at timestamp with time zone,
  PRIMARY KEY (id)
);

CREATE TABLE cascade_revisions (
  id uuid,
  order_id uuid NOT NULL,
  revised_by_id uuid,
  changes jsonb NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE missing_revisions (
  id uuid,
  order_id uuid NOT NULL,
  revised_by_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE part_revisions (
  id uuid,
  order_id uuid NOT NULL,
  revised_by_id uuid,
  PRIMARY KEY (id)
) PARTITION BY RANGE (id);

CREATE TABLE only_revisions (
  id uuid,
  revised_by_id uuid,
  changes jsonb NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE order_history (
  id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE vendor_sync_history (
  id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE ref_pattern (
  note text
);

CREATE TABLE nullable_revisions (
  id uuid,
  order_id uuid NOT NULL,
  revised_by_id uuid NOT NULL,
  changes jsonb NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE plain_revisions (
  id uuid,
  revised_by_id uuid,
  changes jsonb NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE users (
  id uuid
);

CREATE TABLE deleted_user_identities (
  id uuid
);

CREATE TABLE accounts (
  id uuid
);

CREATE TABLE public."Deleted_User_Identities" (
  id uuid
);

CREATE FUNCTION fn_reject_mutation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE public."Deleted_User_Identities" ADD UNIQUE (id);
ALTER TABLE deleted_user_identities ADD UNIQUE (id);
ALTER TABLE accounts ADD UNIQUE (id);
ALTER TABLE order_revisions ADD CONSTRAINT order_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE order_revisions ADD CONSTRAINT order_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE SET NULL;
ALTER TABLE article_votes ADD CONSTRAINT article_votes_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE;
ALTER TABLE thread_votes ADD CONSTRAINT thread_votes_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE;
ALTER TABLE comment_votes ADD CONSTRAINT comment_votes_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE SET NULL;
ALTER TABLE content_votes ADD CONSTRAINT content_votes_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE;
ALTER TABLE order_status_changes ADD CONSTRAINT changed_by_fkey FOREIGN KEY (changed_by_id) REFERENCES deleted_user_identities (id) ON DELETE RESTRICT;
ALTER TABLE invoice_status_changes ADD CONSTRAINT changed_by_fkey FOREIGN KEY (changed_by_id) REFERENCES accounts (id) ON DELETE RESTRICT;
ALTER TABLE payment_status_changes ADD CONSTRAINT changed_by_fkey FOREIGN KEY (changed_by_id) REFERENCES deleted_user_identities (id) ON DELETE SET NULL;
ALTER TABLE refund_status_changes ADD CONSTRAINT changed_by_fkey FOREIGN KEY (changed_by_id) REFERENCES deleted_user_identities (id) ON DELETE RESTRICT;
ALTER TABLE split_changes ADD CONSTRAINT fk_accounts FOREIGN KEY (changed_by_id) REFERENCES accounts (id) ON DELETE RESTRICT;
ALTER TABLE split_changes ADD CONSTRAINT fk_deleted FOREIGN KEY (changed_by_id) REFERENCES deleted_user_identities (id) ON DELETE RESTRICT;
ALTER TABLE qualified_changes ADD CONSTRAINT changed_by_fkey FOREIGN KEY (changed_by_id) REFERENCES public."Deleted_User_Identities" (id) ON DELETE RESTRICT;
ALTER TABLE bad_revisions ADD CONSTRAINT bad_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE cascade_revisions ADD CONSTRAINT cascade_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE cascade_revisions ADD CONSTRAINT cascade_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE CASCADE;
ALTER TABLE missing_revisions ADD CONSTRAINT missing_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE missing_revisions ADD CONSTRAINT missing_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE SET NULL;
ALTER TABLE part_revisions ADD CONSTRAINT part_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE part_revisions ADD CONSTRAINT part_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE SET NULL;
ALTER TABLE only_revisions ADD CONSTRAINT only_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE SET NULL;
ALTER TABLE nullable_revisions ADD CONSTRAINT nullable_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE nullable_revisions ADD CONSTRAINT nullable_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE SET NULL;

CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON order_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON order_status_changes FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON invoice_status_changes FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON payment_status_changes FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON refund_status_changes FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON draft_changes FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON split_changes FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON qualified_changes FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON domain_events FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON audit_events FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON cascade_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON missing_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON part_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON only_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON nullable_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
CREATE TRIGGER reject_mutation BEFORE UPDATE OR DELETE ON plain_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
