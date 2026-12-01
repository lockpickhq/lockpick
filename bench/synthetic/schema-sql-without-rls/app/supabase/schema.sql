create table if not exists public.customers (
  id uuid primary key default gen_random_uuid(),
  name text,
  cpf text
);
create table if not exists private.audit (id bigint primary key, event text);
