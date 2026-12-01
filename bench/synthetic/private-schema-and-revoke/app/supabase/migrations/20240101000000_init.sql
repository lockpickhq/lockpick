create schema if not exists private;
create table private.billing (id bigint primary key, customer text);
create table public.jobs (id bigint primary key);
revoke all on table public.jobs from anon, authenticated;
create temporary table scratch (id int);
