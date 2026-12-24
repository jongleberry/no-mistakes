CREATE TABLE refunds (id uuid CONSTRAINT refunds_pkey PRIMARY KEY, cents bigint NOT NULL, reason text);
