create table public.audit_log (id bigint generated always as identity primary key, actor uuid, action text, at timestamptz default now());
alter table public.audit_log enable row level security;
create policy "log inserts" on public.audit_log for insert with check (true);
