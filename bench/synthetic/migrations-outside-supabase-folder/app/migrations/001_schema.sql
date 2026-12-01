create table public.leads (id serial primary key, email text not null, phone text);
create table public.jobs (id serial primary key, payload jsonb);
