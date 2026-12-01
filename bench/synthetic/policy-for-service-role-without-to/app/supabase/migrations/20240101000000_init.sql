create table public.payments (id uuid primary key, order_id uuid, status text);
alter table public.payments enable row level security;
-- for service role (webhooks)
create policy "service role can insert payments" on public.payments for insert with check (true);
