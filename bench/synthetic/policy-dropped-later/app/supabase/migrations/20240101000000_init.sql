create table public.notes (id bigint primary key, user_id uuid, body text);
alter table public.notes enable row level security;
create policy "Enable all" on public.notes for all using (true);
