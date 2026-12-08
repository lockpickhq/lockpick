# O App do GitHub `lockpick-desktop`

O desktop conecta ao GitHub (DK4 a DK6) pelo **device flow** de um GitHub
App chamado `lockpick-desktop`. Este arquivo é o que o dono precisa para
registrar o App (item 9 do plano da 0.3) e ligar o id dele no build. Nada
aqui é segredo, e nenhum segredo vai para o código ou para o binário.

## O que o App pode e não pode

| Permissão | Por quê |
|---|---|
| `contents: write` | Ler o repositório para varrer (DK5) e criar o branch e o commit da correção (DK6). |
| `pull_requests: write` | Abrir o pull request com a correção (DK6). |
| `metadata: read` | Obrigatória em todo App; listar os repositórios. |

Sem `workflows: write`, sem webhook, sem eventos. O usuário escolhe na
instalação **quais** repositórios o App vê; o desktop só lista esses.

O token é do usuário (user-to-server), fica no chaveiro do computador dele
(Windows Credential Manager, Keychain do macOS, Secret Service no Linux) e
nunca passa por um servidor do Lockpick. Num sistema sem chaveiro o desktop
**não conecta**: ao contrário da chave dos backups, o token do GitHub não
tem fallback em arquivo.

## Registrar

1. Em https://github.com/organizations/lockpickhq/settings/apps/new (ou pelo
   manifesto abaixo), crie o App com:
   - **Name:** `lockpick-desktop`
   - **Homepage URL:** `https://getlockpick.com`
   - **Callback URL:** nenhuma (o device flow não usa)
   - **Webhook:** desligado (`Active` desmarcado)
   - **Permissions:** as três da tabela acima, nada mais
   - **Where can this GitHub App be installed?** Any account
2. Depois de criado, em **General**:
   - marque **Enable Device Flow** (sem isso o desktop recebe
     `device_flow_disabled`);
   - **não gere client secret**. O desktop não usa e não deve existir um
     para vazar;
   - **Expire user authorization tokens:** deixe ligado (o padrão). O token
     vale 8 horas e o desktop tenta renovar com o `refresh_token`; se o
     GitHub pedir o client secret para renovar, o desktop apaga o token e
     pede para conectar de novo. Confira isso no primeiro teste.
3. Copie o **Client ID** (começa com `Iv`). Ele é público.

Manifesto equivalente (para o fluxo de
[criar App por manifesto](https://docs.github.com/apps/sharing-github-apps/registering-a-github-app-from-a-manifest)):

```json
{
  "name": "lockpick-desktop",
  "url": "https://getlockpick.com",
  "description": "Lockpick desktop: scan a repository on your computer and open the fix as a pull request.",
  "public": true,
  "hook_attributes": { "url": "https://getlockpick.com", "active": false },
  "default_permissions": {
    "contents": "write",
    "pull_requests": "write",
    "metadata": "read"
  },
  "default_events": []
}
```

O manifesto não liga o device flow: faça o passo 2 depois.

## Ligar no build

O id entra no binário na hora do build, pela variável de ambiente
`LOCKPICK_GITHUB_CLIENT_ID` (e, se o nome do App mudar,
`LOCKPICK_GITHUB_APP_SLUG`, padrão `lockpick-desktop`).

- **Release:** crie a **variável** (não secret) de repositório
  `LOCKPICK_GITHUB_CLIENT_ID` em Settings > Secrets and variables > Actions >
  Variables. O job `desktop` do `release.yml` passa para o `tauri build`.
- **Local:** `LOCKPICK_GITHUB_CLIENT_ID=Iv23li... npm run tauri dev`.

Sem a variável, o app funciona igual e diz que o GitHub não está disponível
nesta versão. O id é conferido (só letras, dígitos e ponto) antes de ser
usado.

## Rede

Tudo do GitHub passa pelo interruptor `github` de Configurações >
Privacidade e rede, com hosts fixos: `github.com` (device flow),
`api.github.com` (API) e `codeload.github.com` (download do repositório para
varrer). O interruptor liga quando o usuário clica em Conectar e desliga ao
desconectar; desligado, nada do GitHub conecta, e o que estiver em andamento
para.

Desconectar apaga o token deste computador. Para revogar o acesso do App na
conta, o desktop abre https://github.com/settings/apps/authorizations
(revogar pelo app exigiria o client secret).
