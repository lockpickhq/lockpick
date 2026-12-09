create table public.file_items (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users on delete cascade,
  file_id uuid not null,
  content text
);
alter table public.file_items enable row level security;
create policy "own items" on public.file_items
  for all to authenticated using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);
