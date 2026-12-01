create table public.profiles (
  id uuid primary key references auth.users on delete cascade,
  display_name text
);
alter table public.profiles enable row level security;
create policy "own profile" on public.profiles for all to authenticated
  using ((select auth.uid()) = id) with check ((select auth.uid()) = id);

create table public.orders (
  id bigint generated always as identity primary key,
  user_id uuid references auth.users not null,
  total numeric not null
);
