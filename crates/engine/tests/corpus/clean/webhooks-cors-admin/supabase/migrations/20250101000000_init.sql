create table public.orders (
  id bigint generated always as identity primary key,
  user_id uuid not null references auth.users,
  session_id text unique,
  paid boolean not null default false
);
alter table public.orders enable row level security;
create policy "own orders" on public.orders for select to authenticated
  using ((select auth.uid()) = user_id);
create table public.prices (id text primary key, amount int not null);
alter table public.prices enable row level security;
create policy "prices are public" on public.prices for select to anon, authenticated using (true);
