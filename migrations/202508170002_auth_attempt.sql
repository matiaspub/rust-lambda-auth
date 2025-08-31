CREATE TABLE IF NOT EXISTS auth_attempt (
  id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  token_value     text NULL,
  token_id        uuid NULL REFERENCES token(id),
  is_valid        boolean NOT NULL,
  request_body    jsonb NULL,
  request_headers jsonb NULL,
  client_ip       inet NULL,
  created_at      timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_auth_attempt_created_at ON auth_attempt (created_at DESC);
CREATE INDEX IF NOT EXISTS idx_auth_attempt_token_value ON auth_attempt (token_value);
