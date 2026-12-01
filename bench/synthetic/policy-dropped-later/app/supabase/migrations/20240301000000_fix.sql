drop policy if exists "Enable all" on public.notes;
create policy "own notes" on public.notes for all to authenticated using ((select auth.uid()) = user_id);
