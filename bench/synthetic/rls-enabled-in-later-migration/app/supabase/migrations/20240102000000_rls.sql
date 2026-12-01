alter table "public"."invoices" enable row level security;
create policy "own invoices" on public.invoices for select to authenticated using ((select auth.uid()) = user_id);
