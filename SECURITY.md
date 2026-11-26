# Security Policy / Política de Divulgação Responsável

Lockpick is a security tool, so we hold ourselves to the standard we ask of
others. Thank you for helping keep Lockpick and its users safe.

_Português abaixo._

## Scope

- The public Lockpick repositories: engine, CLI, rules, and (later) the
  desktop app and SDKs.
- Lockpick web properties, once they exist (they will be listed here).

Out of scope: third-party services (GitHub, Stripe, Supabase, Firebase...),
social engineering, denial of service / volumetric attacks, physical attacks,
SPF/DMARC findings without impact, and issues that require an already
compromised device.

Examples of in-scope issues: the scanner sending data off the machine, a
crafted project folder that makes `lockpick scan` read or write files outside
the folder or run code, a fix (`lockpick fix`) that makes a project less
secure, secrets printed unmasked in reports or logs.

## How to report

- **Preferred:** GitHub > Security > "Report a vulnerability" (Private
  Vulnerability Reporting) on `lockpickhq/lockpick`.
- E-mail: a `security@` address will be published here before the public
  launch.
- Include: a description, steps to reproduce, impact, and the version
  (`lockpick --version`).
- **Do not open a public issue for security problems.**

## Our timelines

- Acknowledgement: within **3 business days**.
- Initial assessment and severity (CVSS): within **10 business days**.
- Fix: **critical within 30 days**; others within **90 days**.
- Coordinated disclosure: we publish an advisory (GitHub Security Advisory /
  CVE) together with the fix, crediting you if you wish.

## Rules for researchers

- Test only against your own accounts and projects. Do not access, change or
  keep other people's data. If you come across someone else's data, stop, do
  not keep it, and tell us.
- No denial of service, spam, brute force, or automation that degrades a
  service.
- Give us a reasonable time (up to 90 days) before public disclosure.

## Safe harbor

If you act in good faith and follow this policy, we consider your research
authorized, we will not take legal action against you, and if a third party
does, we will make that authorization clear. (We cannot authorize testing of
third-party systems.)

## Rewards

For now: public recognition in a Hall of Fame. A bug bounty with amounts per
severity may come later.

## Vulnerabilities Lockpick finds in third-party projects

When we find a vulnerability in third-party software or libraries, we notify
the maintainer privately, give 90 days for a fix, and only then publish,
never including personal data.

---

# Política de Divulgação Responsável (português)

## Escopo
- Repositórios públicos do Lockpick (motor, CLI, regras e, depois, app
  desktop e SDKs).
- Sites do Lockpick, quando existirem (serão listados aqui).

Fora do escopo: serviços de terceiros (GitHub, Stripe, Supabase, Firebase…),
engenharia social, DoS/volume, ataques físicos, SPF/DMARC sem impacto, falhas
que exigem dispositivo já comprometido.

## Como reportar
- **Preferencial:** GitHub > Security > "Report a vulnerability" no
  `lockpickhq/lockpick`.
- E-mail: um endereço `security@` será publicado aqui antes do lançamento.
- Inclua descrição, passos para reproduzir, impacto e versão.
- **Não abra issue pública para falhas de segurança.**

## Nossos prazos
- Confirmação de recebimento: até **3 dias úteis**.
- Avaliação inicial e severidade (CVSS): até **10 dias úteis**.
- Correção: **críticas em até 30 dias**; demais em até **90 dias**.
- Divulgação coordenada: publicamos um aviso (GitHub Security Advisory / CVE)
  junto com a correção, com crédito a você, se quiser.

## Regras para pesquisadores
- Teste só com contas e projetos seus; não acesse, altere ou guarde dados de
  outras pessoas. Se encontrar dados alheios, pare, não guarde e nos avise.
- Nada de DoS, spam, força bruta ou automação que degrade o serviço.
- Dê-nos prazo razoável (até 90 dias) antes de divulgar publicamente.

## Safe harbor
Se você agir de boa-fé e seguir esta política, consideramos sua pesquisa
autorizada, não tomaremos medidas legais contra você e, se um terceiro o
fizer, deixaremos clara essa autorização. (Não podemos autorizar testes em
sistemas de terceiros.)

## Recompensas
Por enquanto: reconhecimento público no Hall da Fama. No futuro, um programa
de bug bounty com valores por severidade.

## Falhas encontradas pelo Lockpick em projetos de terceiros
Avisamos o mantenedor em privado, damos 90 dias para correção e só então
publicamos, sem dados pessoais.
