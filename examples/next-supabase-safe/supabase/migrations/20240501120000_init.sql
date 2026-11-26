create table public.profiles (
  id uuid primary key references auth.users on delete cascade,
  full_name text,
  avatar_url text
);
alter table public.profiles enable row level security;
create policy "Users read their own profile" on public.profiles
  for select to authenticated using ((select auth.uid()) = id);
create policy "Users update their own profile" on public.profiles
  for update to authenticated using ((select auth.uid()) = id) with check ((select auth.uid()) = id);

create table public.orders (
  id bigint generated always as identity primary key,
  user_id uuid not null references auth.users,
  stripe_session_id text,
  total_cents integer not null,
  status text not null default 'pending',
  shipping_address text
);
alter table public.orders enable row level security;
create policy "Users read their own orders" on public.orders
  for select to authenticated using ((select auth.uid()) = user_id);
create policy "Users update their own orders" on public.orders
  for update to authenticated using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);

create view public.order_totals with (security_invoker = true) as
  select user_id, sum(total_cents) as total from public.orders group by user_id;
