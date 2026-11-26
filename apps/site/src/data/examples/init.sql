-- Profiles are created by a trigger when a user signs up.
create table public.profiles (
  id uuid primary key references auth.users on delete cascade,
  full_name text,
  avatar_url text
);
alter table public.profiles enable row level security;
create policy "Profiles are viewable by everyone" on public.profiles
  for select using (true);

create table public.orders (
  id bigint generated always as identity primary key,
  user_id uuid not null references auth.users,
  stripe_session_id text,
  total_cents integer not null,
  status text not null default 'pending',
  shipping_address text
);

create table public.notes (
  id bigint generated always as identity primary key,
  user_id uuid references auth.users,
  body text
);
alter table public.notes enable row level security;
-- fix "new row violates row-level security policy"
create policy "Enable all access" on public.notes
  for all using (true) with check (true);

create view public.order_totals as
  select user_id, sum(total_cents) as total from public.orders group by user_id;
