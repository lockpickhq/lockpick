create table public.documents (id uuid primary key, owner uuid, content text);
alter table public.documents enable row level security;
create policy "logged in users" on public.documents for select using (auth.role() = 'authenticated');
