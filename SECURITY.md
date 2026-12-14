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

## Supported versions

| Version | Security fixes |
|---|---|
| latest minor (0.2.x once out, today 0.1.x) | yes |
| the minor before it | critical issues only, for 3 months after the new minor |
| older | no: please update (`lockpick --version`) |

## Our timelines

- Acknowledgement: within **2 business days**.
- Initial assessment and severity (CVSS): within **5 business days**.
- Fix or mitigation: **critical within 72 hours** of confirming it; **high
  within 14 days**; others within **90 days**.
- Coordinated disclosure: we publish an advisory (GitHub Security Advisory /
  CVE) together with the fix, crediting you if you wish.

## How we tell you about a fix

- A GitHub Security Advisory on `lockpickhq/lockpick` (watch the repository
  with "Security alerts" on to get it by e-mail), which also reaches the
  RustSec and GitHub advisory databases, so `cargo deny`, `cargo audit`,
  Dependabot and Renovate warn you.
- A **Security** section in `CHANGELOG.md` and in the release notes.

## Verifying what you install

Every release is built by `.github/workflows/release.yml` from a `v*` tag on
`main`, after a manual approval, and ships with:

- `SHA256SUMS`, signed with Sigstore keyless (`SHA256SUMS.sigstore.json`);
  the installers check it;
- SLSA build provenance for every file:
  `gh attestation verify <file> --repo lockpickhq/lockpick`;
- CycloneDX SBOMs (`lockpick-cli.cdx.json`, `lockpick-desktop.cdx.json`,
  `lockpick-desktop-frontend.cdx.json`), attested against the files they
  describe;
- npm packages with npm provenance, published by trusted publishing (no
  long-lived tokens).

The Linux x86_64 CLI is reproducible: CI builds it twice, on different
machines and folders, and the bytes must match. See
[docs/RELEASING.md](docs/RELEASING.md#verifying-a-release) for the commands.

## Known and accepted risks (desktop 0.5)

The desktop's 0.5 security review closed every finding above
"informational". What stays, on purpose:

- **Installers are not code-signed** (Authenticode, Apple notarization)
  until the company is registered; Windows SmartScreen and macOS
  Gatekeeper warn on first run. Check the files as described above.
- **The release runs `npm ci` with install scripts** for the desktop's
  front-end build: the lockfile pins every package, `npm audit` (all
  dependencies) runs on every pull request, and the job holds no signing
  key.
- **The leaked-key assistant reads the project's own `.git`** (objects,
  history, `commondir`) with no time limit, read-only and without running
  git: a hostile repository can only make that one check slow.

Closed in 0.5: the fix journal (outside the project, sealed and
authenticated, recovered only after the user confirms the list), secrets
hidden in the fix preview, shortcuts behind dialogs, the keychain fallback
shown in Settings, folders from arguments opened only after a yes, the data
folder owner-only, the browser opened by absolute path, network switches and
update installs confirmed in a system dialog, and a cap on stored scans.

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

## Versões com suporte

| Versão | Correções de segurança |
|---|---|
| última minor (0.2.x quando sair, hoje 0.1.x) | sim |
| a minor anterior | só falhas críticas, por 3 meses depois da nova minor |
| mais antigas | não: atualize (`lockpick --version`) |

## Nossos prazos
- Confirmação de recebimento: até **2 dias úteis**.
- Avaliação inicial e severidade (CVSS): até **5 dias úteis**.
- Correção ou mitigação: **críticas em até 72 horas** depois de confirmadas;
  **altas em até 14 dias**; demais em até **90 dias**.
- Divulgação coordenada: publicamos um aviso (GitHub Security Advisory / CVE)
  junto com a correção, com crédito a você, se quiser.

## Como avisamos de uma correção
- Um GitHub Security Advisory no `lockpickhq/lockpick` (acompanhe o
  repositório com "Security alerts" ligado para receber por e-mail), que
  também chega às bases RustSec e GitHub, então `cargo deny`, `cargo audit`,
  Dependabot e Renovate avisam você.
- Uma seção **Security** no `CHANGELOG.md` e nas notas da release.

## Como conferir o que você instala
Cada release é gerada pelo `.github/workflows/release.yml` a partir de uma
tag `v*` na `main`, depois de uma aprovação manual, e traz:
- `SHA256SUMS` assinado com Sigstore keyless (`SHA256SUMS.sigstore.json`),
  que os instaladores conferem;
- proveniência SLSA de cada arquivo:
  `gh attestation verify <arquivo> --repo lockpickhq/lockpick`;
- SBOMs CycloneDX (`lockpick-cli.cdx.json`, `lockpick-desktop.cdx.json`,
  `lockpick-desktop-frontend.cdx.json`), atestados junto dos arquivos que
  descrevem;
- pacotes npm com proveniência, publicados por *trusted publishing* (sem
  token de longa duração).

A CLI Linux x86_64 é reproduzível: a CI compila duas vezes, em máquinas e
pastas diferentes, e os bytes têm de ser iguais. Os comandos estão em
[docs/RELEASING.md](docs/RELEASING.md#verifying-a-release).

## Riscos conhecidos e aceitos (desktop 0.5)

A revisão de segurança da 0.5 do desktop fechou todo achado acima de
"informativo". O que fica, de propósito:

- **Os instaladores não têm assinatura de código** (Authenticode,
  notarização da Apple) até o registro da empresa; o SmartScreen do Windows
  e o Gatekeeper do macOS avisam na primeira abertura. Confira os arquivos
  como descrito acima.
- **A release roda `npm ci` com scripts de instalação** no build do front do
  desktop: o lockfile fixa cada pacote, o `npm audit` (todas as
  dependências) roda em todo pull request, e o job não tem chave de
  assinatura.
- **O assistente de chave vazada lê o `.git` do próprio projeto** (objetos,
  histórico, `commondir`) sem limite de tempo, só leitura e sem rodar o git:
  um repositório hostil só consegue deixar essa conferência lenta.

Fechado na 0.5: o registro da correção (fora do projeto, cifrado e
autenticado, recuperado só depois que o usuário confirma a lista), segredos
escondidos na prévia da correção, atalhos atrás de diálogos, a queda do
chaveiro mostrada em Configurações, pastas por argumento abertas só depois
do sim, a pasta de dados só do usuário, o navegador aberto por caminho
absoluto, interruptores de rede e instalação de atualização confirmados num
diálogo do sistema, e um limite de varreduras guardadas.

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
