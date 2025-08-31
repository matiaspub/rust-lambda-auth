-- extensions (для gen_random_uuid и jsonb по умолчанию есть)
CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE IF NOT EXISTS token (
  id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  value        text NOT NULL UNIQUE,
  is_active    boolean NOT NULL DEFAULT true,
  expires_at   timestamptz NULL,
  created_at   timestamptz NOT NULL DEFAULT now(),
  updated_at   timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_token_active ON token (is_active);
