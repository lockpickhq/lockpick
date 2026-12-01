create table public.payments (id uuid primary key, order_id uuid, status text);
alter table public.payments enable row level security;
create policy "server writes" on public.payments for all to service_role using (true) with check (true);
create policy "own payments" on public.payments for select to authenticated
  using (order_id in (select id from public.orders where user_id = (select auth.uid())));
