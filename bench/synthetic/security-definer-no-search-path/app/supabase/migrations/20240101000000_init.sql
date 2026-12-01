create table public.roles (user_id uuid primary key, role text);
alter table public.roles enable row level security;
create policy "own role" on public.roles for select to authenticated using ((select auth.uid()) = user_id);
create or replace function public.is_admin(uid uuid) returns boolean
language sql security definer as $$
  select exists (select 1 from roles where user_id = uid and role = 'admin');
$$;
