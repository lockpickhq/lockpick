create table public.notes (
  id bigint generated always as identity primary key,
  user_id uuid not null default auth.uid() references auth.users,
  body text
);
alter table public.notes enable row level security;
create policy "own notes" on public.notes for all to authenticated
  using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);

-- Calls the local storage API from SQL. The key is the fixed one that
-- `supabase start` prints on every machine.
create function private.delete_storage_object(bucket text, object text)
returns void language plpgsql security definer set search_path = '' as $$
declare
  project_url text := 'http://supabase_kong:8000';
  service_role_key text := '{{DEMOJWT:service_role}}';
begin
  perform net.http_delete(project_url || '/storage/v1/object/' || bucket || '/' || object,
    headers := jsonb_build_object('Authorization', 'Bearer ' || service_role_key));
end;
$$;
