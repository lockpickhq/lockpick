create table public.messages (id uuid primary key default gen_random_uuid(), user_id uuid, body text);
alter table public.messages enable row level security;
create policy "own messages" on public.messages for select to authenticated using ((select auth.uid()) = user_id);
