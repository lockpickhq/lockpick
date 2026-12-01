create table public.profiles (id uuid primary key, email text, phone text);
alter table public.profiles enable row level security;
create policy "Public profiles are viewable by everyone." on public.profiles for select using (true);
